// Position representation and move making/unmaking
// See docs/01_representation_du_plateau.md

use crate::types::*;
use crate::bitboard;
use crate::evaluate;
use crate::zobrist::Zobrist;

#[derive(Clone)]
pub struct StateInfo {

    pub key: Key,
    pub pawn_key: Key,
    pub material_key: Key,
    pub minor_piece_key: Key,
    pub non_pawn_key: [Key; 2],
    pub non_pawn_material: [Value; 2],
    pub castling_rights: CastlingRights,
    pub rule50: i32,
    pub plies_from_null: i32,
    pub ep_square: Square,
    pub checkers_bb: Bitboard,
    pub captured_piece: Piece,
    pub blockers_for_king: [Bitboard; 2],
    pub pinners: [Bitboard; 2],
    pub check_squares: [Bitboard; 8],
    pub repetition: i32,
    pub psq_score: Score,
}

impl Default for StateInfo {
    fn default() -> Self {
        StateInfo {
            key: 0,
            pawn_key: 0,
            material_key: 0,
            minor_piece_key: 0,
            non_pawn_key: [0; 2],
            non_pawn_material: [0; 2],
            castling_rights: CastlingRights::NONE,
            rule50: 0,
            plies_from_null: 0,
            ep_square: Square::None,
            checkers_bb: 0,
            captured_piece: Piece::NoPiece,
            blockers_for_king: [0; 2],
            pinners: [0; 2],
            check_squares: [0; 8],
            repetition: 0,
            psq_score: 0,
        }
    }
}

// Castling mask: when a piece moves from or to a given square,
// AND castling rights with the mask for that square.
// All bits set (0xF) means "no castling rights are lost."
static mut CASTLING_MASK: [u8; 64] = [0xFF; 64];

// Cuckoo tables for repetition detection
static mut CUCKOO_KEYS: [Key; 8192] = [0; 8192];
static mut CUCKOO_MOVES: [Move; 8192] = [Move::NONE; 8192];

pub fn init_position(zobrist: &Zobrist) {
    // Initialize castling masks
    unsafe {
        // Start with all bits set (no rights lost)
        CASTLING_MASK = [0xFF; 64];
        // Moving from/to these squares loses the corresponding right
        CASTLING_MASK[Square::A1 as usize] &= !CastlingRights::WHITE_OOO.0;
        CASTLING_MASK[Square::E1 as usize] &= !(CastlingRights::WHITE_OO.0 | CastlingRights::WHITE_OOO.0);
        CASTLING_MASK[Square::H1 as usize] &= !CastlingRights::WHITE_OO.0;
        CASTLING_MASK[Square::A8 as usize] &= !CastlingRights::BLACK_OOO.0;
        CASTLING_MASK[Square::E8 as usize] &= !(CastlingRights::BLACK_OO.0 | CastlingRights::BLACK_OOO.0);
        CASTLING_MASK[Square::H8 as usize] &= !CastlingRights::BLACK_OO.0;
    }

    // Initialize cuckoo tables for repetition detection
    unsafe {
        CUCKOO_KEYS = [0; 8192];
        CUCKOO_MOVES = [Move::NONE; 8192];
    }

    // For each non-pawn piece and each pair of squares where the piece attacks
    let pieces = [
        Piece::WhiteKnight, Piece::WhiteBishop, Piece::WhiteRook, Piece::WhiteQueen, Piece::WhiteKing,
        Piece::BlackKnight, Piece::BlackBishop, Piece::BlackRook, Piece::BlackQueen, Piece::BlackKing,
    ];

    for &pc in &pieces {
        let pt = pc.piece_type();
        for s1 in 0..64u8 {
            let sq1 = Square::new(s1);
            // Get attacks from s1 on empty board
            let attacks = match pt {
                PieceType::Knight => bitboard::knight_attacks(sq1),
                PieceType::Bishop => bitboard::bishop_attacks(sq1, 0),
                PieceType::Rook => bitboard::rook_attacks(sq1, 0),
                PieceType::Queen => bitboard::queen_attacks(sq1, 0),
                PieceType::King => bitboard::king_attacks(sq1),
                _ => continue,
            };

            let mut att = attacks;
            while att != 0 {
                let sq2 = bitboard::pop_lsb(&mut att);
                let s2 = sq2 as u8;
                if s1 < s2 {
                    // Compute the cuckoo key
                    let key = zobrist.psq[pc as usize][s1 as usize]
                        ^ zobrist.psq[pc as usize][s2 as usize]
                        ^ zobrist.side;
                    let mv = Move::new(sq1, sq2);

                    let mut i = cuckoo_h1(key);
                    unsafe {
                        let mut cur_key = key;
                        let mut cur_mv = mv;
                        // Cuckoo insertion with eviction chain (bounded like Stockfish)
                        for _ in 0..100 {
                            let tmp_key = CUCKOO_KEYS[i];
                            let tmp_mv = CUCKOO_MOVES[i];
                            CUCKOO_KEYS[i] = cur_key;
                            CUCKOO_MOVES[i] = cur_mv;
                            if tmp_key == 0 {
                                break;
                            }
                            // Evicted entry, try alternate slot
                            i = if i == cuckoo_h1(tmp_key) {
                                cuckoo_h2(tmp_key)
                            } else {
                                cuckoo_h1(tmp_key)
                            };
                            cur_key = tmp_key;
                            cur_mv = tmp_mv;
                        }
                    }
                }
            }
        }
    }
}

fn cuckoo_h1(key: Key) -> usize {
    (key & 0x1FFF) as usize
}

fn cuckoo_h2(key: Key) -> usize {
    ((key >> 16) & 0x1FFF) as usize
}

#[derive(Clone)]
pub struct Position {
    pub board: [Piece; 64],
    pub by_type_bb: [Bitboard; 8],
    pub by_color_bb: [Bitboard; 2],
    pub piece_count: [[u8; 8]; 2],
    pub side_to_move: Color,
    pub game_ply: i32,
    pub states: Vec<StateInfo>,
    pub zobrist: Zobrist,
}

impl Default for Position {
    fn default() -> Self {
        Self::new()
    }
}

impl Position {
    pub fn new() -> Self {
        let mut states = Vec::with_capacity(512);
        states.push(StateInfo::default());
        Position {
            board: [Piece::NoPiece; 64],
            by_type_bb: [0; 8],
            by_color_bb: [0; 2],
            piece_count: [[0; 8]; 2],
            side_to_move: Color::White,
            game_ply: 0,
            states,
            zobrist: Zobrist::new(),
        }
    }

    pub fn pieces_by_type(&self, pt: PieceType) -> Bitboard {
        self.by_type_bb[pt as usize]
    }

    pub fn pieces_by_color(&self, c: Color) -> Bitboard {
        self.by_color_bb[c as usize]
    }

    #[inline]
    pub fn pieces(&self, c: Color, pt: PieceType) -> Bitboard {
        self.by_color_bb[c as usize] & self.by_type_bb[pt as usize]
    }

    #[inline]
    pub fn pieces_two(&self, pt1: PieceType, pt2: PieceType) -> Bitboard {
        self.by_type_bb[pt1 as usize] | self.by_type_bb[pt2 as usize]
    }

    #[inline]
    pub fn piece_on(&self, sq: Square) -> Piece {
        self.board[sq as u8 as usize]
    }

    #[inline]
    pub fn occupied(&self) -> Bitboard {
        self.by_color_bb[0] | self.by_color_bb[1]
    }

    #[inline]
    pub fn empty(&self) -> Bitboard {
        !self.occupied()
    }

    #[inline]
    pub fn put_piece(&mut self, pc: Piece, sq: Square) {
        let bb = bitboard::square_bb(sq);
        self.board[sq as u8 as usize] = pc;
        self.by_type_bb[PieceType::AllPieces as usize] |= bb;
        self.by_type_bb[pc.piece_type() as usize] |= bb;
        self.by_color_bb[pc.color() as usize] |= bb;
        self.piece_count[pc.color() as usize][pc.piece_type() as usize] += 1;
    }

    #[inline]
    pub fn remove_piece(&mut self, sq: Square) {
        let pc = self.board[sq as u8 as usize];
        let bb = bitboard::square_bb(sq);
        self.board[sq as u8 as usize] = Piece::NoPiece;
        self.by_type_bb[PieceType::AllPieces as usize] ^= bb;
        self.by_type_bb[pc.piece_type() as usize] ^= bb;
        self.by_color_bb[pc.color() as usize] ^= bb;
        self.piece_count[pc.color() as usize][pc.piece_type() as usize] -= 1;
    }

    #[inline]
    pub fn move_piece(&mut self, from: Square, to: Square) {
        let pc = self.board[from as u8 as usize];
        let from_to_bb = bitboard::square_bb(from) ^ bitboard::square_bb(to);
        self.board[from as u8 as usize] = Piece::NoPiece;
        self.board[to as u8 as usize] = pc;
        self.by_type_bb[PieceType::AllPieces as usize] ^= from_to_bb;
        self.by_type_bb[pc.piece_type() as usize] ^= from_to_bb;
        self.by_color_bb[pc.color() as usize] ^= from_to_bb;
    }

    #[inline]
    pub fn king_square(&self, c: Color) -> Square {
        let bb = self.pieces(c, PieceType::King);
        debug_assert!(bb != 0, "No king for {:?}", c);
        Square::new((bb.trailing_zeros() as u8).min(63))
    }

    #[inline]
    pub fn state(&self) -> &StateInfo {
        self.states.last().unwrap()
    }

    pub fn state_mut(&mut self) -> &mut StateInfo {
        self.states.last_mut().unwrap()
    }

    pub fn checkers(&self) -> Bitboard {
        self.state().checkers_bb
    }

    pub fn in_check(&self) -> bool {
        self.checkers() != 0
    }

    pub fn set_startpos(&mut self) {
        self.set_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
    }

    pub fn set_fen(&mut self, fen: &str) {
        self.board = [Piece::NoPiece; 64];
        self.by_type_bb = [0; 8];
        self.by_color_bb = [0; 2];
        self.piece_count = [[0; 8]; 2];
        self.states.clear();
        self.states.push(StateInfo::default());

        let parts: Vec<&str> = fen.split_whitespace().collect();
        if parts.is_empty() { return; }

        // Parse piece placement
        let mut rank = 7i8;
        let mut file = 0i8;
        for ch in parts[0].chars() {
            match ch {
                '/' => { rank -= 1; file = 0; }
                '1'..='8' => file += ch as i8 - '0' as i8,
                _ => {
                    let pc = char_to_piece(ch);
                    if pc != Piece::NoPiece {
                        let sq = Square::make(file as u8, rank as u8);
                        self.put_piece(pc, sq);
                    }
                    file += 1;
                }
            }
        }

        // Side to move
        if parts.len() > 1 {
            self.side_to_move = if parts[1] == "b" { Color::Black } else { Color::White };
        }

        // Castling
        if parts.len() > 2 {
            let mut cr = 0u8;
            for ch in parts[2].chars() {
                match ch {
                    'K' => cr |= CastlingRights::WHITE_OO.0,
                    'Q' => cr |= CastlingRights::WHITE_OOO.0,
                    'k' => cr |= CastlingRights::BLACK_OO.0,
                    'q' => cr |= CastlingRights::BLACK_OOO.0,
                    _ => {}
                }
            }
            self.state_mut().castling_rights = CastlingRights(cr);
        }

        // En passant
        if parts.len() > 3 && parts[3] != "-" {
            let chars: Vec<char> = parts[3].chars().collect();
            if chars.len() == 2 {
                let f = chars[0] as u8 - b'a';
                let r = chars[1] as u8 - b'1';
                self.state_mut().ep_square = Square::make(f, r);
            }
        }

        // Rule 50
        if parts.len() > 4 {
            self.state_mut().rule50 = parts[4].parse().unwrap_or(0);
        }

        // Move number
        if parts.len() > 5 {
            let move_num: i32 = parts[5].parse().unwrap_or(1);
            self.game_ply = 2 * (move_num - 1) + if self.side_to_move == Color::Black { 1 } else { 0 };
        }

        // Compute all keys
        self.compute_key();
        self.compute_pawn_key();
        self.compute_material_key();
        self.compute_non_pawn_material();
        self.compute_non_pawn_keys();
        self.compute_psq_score();

        // Compute checkers
        let ksq = self.king_square(self.side_to_move);
        self.state_mut().checkers_bb = self.attackers_to(ksq, self.occupied()) & self.pieces_by_color(self.side_to_move.opposite());

        // Compute check info
        self.set_check_info();
    }

    fn compute_key(&mut self) {
        let mut k: Key = 0;
        for sq in 0..64u8 {
            let pc = self.board[sq as usize];
            if pc != Piece::NoPiece {
                k ^= self.zobrist.psq[pc as usize][sq as usize];
            }
        }
        if self.side_to_move == Color::Black {
            k ^= self.zobrist.side;
        }
        let cr = self.state().castling_rights.0 as usize;
        k ^= self.zobrist.castling[cr];
        if self.state().ep_square != Square::None {
            k ^= self.zobrist.enpassant[self.state().ep_square.file() as usize];
        }
        self.state_mut().key = k;
    }

    fn compute_pawn_key(&mut self) {
        let mut k: Key = 0;
        let mut pawns = self.pieces_by_type(PieceType::Pawn);
        while pawns != 0 {
            let sq = bitboard::pop_lsb(&mut pawns);
            let pc = self.piece_on(sq);
            k ^= self.zobrist.psq[pc as usize][sq as u8 as usize];
        }
        self.state_mut().pawn_key = k;
    }

    fn compute_material_key(&mut self) {
        let mut k: Key = 0;
        for color in [Color::White, Color::Black] {
            for pt in [PieceType::Pawn, PieceType::Knight, PieceType::Bishop,
                       PieceType::Rook, PieceType::Queen] {
                let pc = Piece::make(color, pt);
                let count = self.piece_count[color as usize][pt as usize];
                for i in 0..count {
                    k ^= self.zobrist.psq[pc as usize][i as usize];
                }
            }
        }
        self.state_mut().material_key = k;
    }

    fn compute_non_pawn_material(&mut self) {
        for color in [Color::White, Color::Black] {
            let mut npm = 0;
            for pt in [PieceType::Knight, PieceType::Bishop, PieceType::Rook, PieceType::Queen] {
                npm += self.piece_count[color as usize][pt as usize] as Value * PIECE_VALUE_MG[pt as usize];
            }
            self.state_mut().non_pawn_material[color as usize] = npm;
        }
    }

    fn compute_non_pawn_keys(&mut self) {
        for color in [Color::White, Color::Black] {
            let mut k: Key = 0;
            for pt in [PieceType::Knight, PieceType::Bishop, PieceType::Rook, PieceType::Queen, PieceType::King] {
                let mut pieces = self.pieces(color, pt);
                while pieces != 0 {
                    let sq = bitboard::pop_lsb(&mut pieces);
                    let pc = Piece::make(color, pt);
                    k ^= self.zobrist.psq[pc as usize][sq as u8 as usize];
                }
            }
            self.state_mut().non_pawn_key[color as usize] = k;
        }
    }

    fn compute_psq_score(&mut self) {
        let psq = evaluate::psq_table();
        let mut score: Score = 0;
        for sq_idx in 0..64u8 {
            let pc = self.board[sq_idx as usize];
            if pc != Piece::NoPiece {
                score += psq.table[pc as usize][sq_idx as usize];
            }
        }
        self.state_mut().psq_score = score;
    }

    /// Compute slider_blockers: pieces of any color that block sliding attacks
    /// to the king square of the given color. Also fills the pinners bitboard.
    #[inline]
    pub fn slider_blockers(&self, sliders: Bitboard, ksq: Square, pinners: &mut Bitboard) -> Bitboard {
        let mut blockers = 0u64;
        *pinners = 0;

        // Snipers: sliders that could attack ksq if blockers were removed
        let snipers = ((bitboard::rook_attacks(ksq, 0) & self.pieces_two(PieceType::Rook, PieceType::Queen))
            | (bitboard::bishop_attacks(ksq, 0) & self.pieces_two(PieceType::Bishop, PieceType::Queen)))
            & sliders;

        let occupied = self.occupied() ^ (snipers & !bitboard::square_bb(ksq));

        let mut s = snipers;
        while s != 0 {
            let sq = bitboard::pop_lsb(&mut s);
            let between = bitboard::between_bb(ksq, sq) & occupied;

            // If exactly one piece between sniper and king, it's a blocker
            if between != 0 && !bitboard::more_than_one(between) {
                blockers |= between;
                // If the blocker is the same color as the king, the sniper is a pinner
                let king_color = self.piece_on(ksq).color();
                if between & self.pieces_by_color(king_color) != 0 {
                    *pinners |= bitboard::square_bb(sq);
                }
            }
        }

        blockers
    }

    /// Set check info: blockers, pinners, and check squares for each piece type
    pub fn set_check_info(&mut self) {
        let us = self.side_to_move;
        let them = us.opposite();
        let ksq = self.king_square(them);
        let occupied = self.occupied();

        // Compute blockers for both kings
        let mut pinners_w = 0u64;
        let mut pinners_b = 0u64;
        let blockers_w = self.slider_blockers(self.pieces_by_color(Color::Black), self.king_square(Color::White), &mut pinners_w);
        let blockers_b = self.slider_blockers(self.pieces_by_color(Color::White), self.king_square(Color::Black), &mut pinners_b);

        // Compute check squares before borrowing state mutably
        let check_pawn = bitboard::pawn_attacks(them, ksq);
        let check_knight = bitboard::knight_attacks(ksq);
        let check_bishop = bitboard::bishop_attacks(ksq, occupied);
        let check_rook = bitboard::rook_attacks(ksq, occupied);
        let check_queen = check_bishop | check_rook;

        let st = self.state_mut();
        st.blockers_for_king[Color::White as usize] = blockers_w;
        st.blockers_for_king[Color::Black as usize] = blockers_b;
        st.pinners[Color::White as usize] = pinners_w;
        st.pinners[Color::Black as usize] = pinners_b;

        st.check_squares[PieceType::Pawn as usize] = check_pawn;
        st.check_squares[PieceType::Knight as usize] = check_knight;
        st.check_squares[PieceType::Bishop as usize] = check_bishop;
        st.check_squares[PieceType::Rook as usize] = check_rook;
        st.check_squares[PieceType::Queen as usize] = check_queen;
        st.check_squares[PieceType::King as usize] = 0;
    }

    // Need to re-borrow self for set_check_info after modifying state
    // This version operates on the internal fields directly

    #[inline]
    pub fn attackers_to(&self, sq: Square, occupied: Bitboard) -> Bitboard {
        let mut attackers = 0u64;
        // Pawns
        attackers |= bitboard::pawn_attacks(Color::Black, sq) & self.pieces(Color::White, PieceType::Pawn);
        attackers |= bitboard::pawn_attacks(Color::White, sq) & self.pieces(Color::Black, PieceType::Pawn);
        // Knights
        attackers |= bitboard::knight_attacks(sq) & self.pieces_by_type(PieceType::Knight);
        // Bishops & Queens
        attackers |= bitboard::bishop_attacks(sq, occupied) & (self.pieces_by_type(PieceType::Bishop) | self.pieces_by_type(PieceType::Queen));
        // Rooks & Queens
        attackers |= bitboard::rook_attacks(sq, occupied) & (self.pieces_by_type(PieceType::Rook) | self.pieces_by_type(PieceType::Queen));
        // Kings
        attackers |= bitboard::king_attacks(sq) & self.pieces_by_type(PieceType::King);
        attackers
    }

    /// Check if a move is pseudo-legal (valid for current position).
    /// This filters out TT moves from hash collisions.
    pub fn pseudo_legal(&self, m: Move) -> bool {
        let us = self.side_to_move;
        let them = us.opposite();
        let from = m.from_sq();
        let to = m.to_sq();

        // Basic sanity checks
        if from as u8 >= 64 || to as u8 >= 64 || from == to {
            return false;
        }

        let pc = self.piece_on(from);
        // Must have a piece of the right color on from
        if pc == Piece::NoPiece || pc.color() != us {
            return false;
        }

        // Cannot capture own piece (except castling where to = rook square)
        if m.move_type() != MoveType::Castling {
            let target = self.piece_on(to);
            if target != Piece::NoPiece && target.color() == us {
                return false;
            }
        }

        let pt = pc.piece_type();
        let to_bb = bitboard::square_bb(to);
        let occ = self.occupied();

        match m.move_type() {
            MoveType::Castling => {
                // Verify king is on from and rook is on to
                if pt != PieceType::King { return false; }
                let target_pc = self.piece_on(to);
                if target_pc.piece_type() != PieceType::Rook || target_pc.color() != us {
                    return false;
                }
                // Verify castling rights exist for this side
                let kingside = to > from;
                let right = match (us, kingside) {
                    (Color::White, true) => CastlingRights::WHITE_OO,
                    (Color::White, false) => CastlingRights::WHITE_OOO,
                    (Color::Black, true) => CastlingRights::BLACK_OO,
                    (_, false) => CastlingRights::BLACK_OOO,
                };
                if !self.state().castling_rights.has(right) {
                    return false;
                }
                true
            }
            MoveType::EnPassant => {
                // Must be a pawn, EP square must match
                if pt != PieceType::Pawn { return false; }
                if to != self.state().ep_square { return false; }
                bitboard::pawn_attacks(us, from) & to_bb != 0
            }
            MoveType::Promotion => {
                // Must be a pawn on the correct rank moving to the promotion rank
                if pt != PieceType::Pawn { return false; }
                let (promo_rank, pre_promo_rank) = match us {
                    Color::White => (7u8, 6u8),
                    Color::Black => (0u8, 1u8),
                };
                if to.rank() != promo_rank || from.rank() != pre_promo_rank {
                    return false;
                }
                let target = self.piece_on(to);
                if from.file() == to.file() {
                    // Push promotion: target must be empty
                    target == Piece::NoPiece
                } else {
                    // Capture promotion: target must be enemy
                    target != Piece::NoPiece && target.color() == them
                        && bitboard::pawn_attacks(us, from) & to_bb != 0
                }
            }
            MoveType::Normal => {
                match pt {
                    PieceType::Pawn => {
                        let target = self.piece_on(to);
                        // Check direction: white pawns go up (+8), black pawns go down (-8)
                        let diff = to as i8 - from as i8;
                        let forward = match us { Color::White => diff > 0, Color::Black => diff < 0 };
                        if !forward { return false; }

                        if from.file() == to.file() {
                            // Push: target must be empty
                            if target != Piece::NoPiece { return false; }
                            let adiff = diff.abs();
                            if adiff == 8 {
                                true
                            } else if adiff == 16 {
                                // Double push: correct starting rank + intermediate empty
                                let start_rank = match us { Color::White => 1, Color::Black => 6 };
                                if from.rank() != start_rank { return false; }
                                let mid = Square::new(((from as u8 as i8 + to as i8) / 2) as u8);
                                self.piece_on(mid) == Piece::NoPiece
                            } else {
                                false
                            }
                        } else {
                            // Capture: must be diagonal, target must be enemy
                            target != Piece::NoPiece && target.color() == them
                                && bitboard::pawn_attacks(us, from) & to_bb != 0
                        }
                    }
                    PieceType::Knight => bitboard::knight_attacks(from) & to_bb != 0,
                    PieceType::Bishop => bitboard::bishop_attacks(from, occ) & to_bb != 0,
                    PieceType::Rook => bitboard::rook_attacks(from, occ) & to_bb != 0,
                    PieceType::Queen => {
                        (bitboard::bishop_attacks(from, occ) | bitboard::rook_attacks(from, occ)) & to_bb != 0
                    }
                    PieceType::King => bitboard::king_attacks(from) & to_bb != 0,
                    _ => false,
                }
            }
        }
    }

    /// Check if a move is legal (assuming it is pseudo-legal)
    pub fn is_legal(&self, m: Move) -> bool {
        let us = self.side_to_move;
        let from = m.from_sq();
        let to = m.to_sq();

        // En passant moves are special
        if m.move_type() == MoveType::EnPassant {
            let ksq = self.king_square(us);
            let capsq = match us {
                Color::White => Square::new((to as u8).wrapping_sub(8)),
                Color::Black => Square::new((to as u8).wrapping_add(8)),
            };
            let occupied = (self.occupied() ^ bitboard::square_bb(from) ^ bitboard::square_bb(capsq))
                | bitboard::square_bb(to);

            // Check that king is not in check after the move
            return (bitboard::rook_attacks(ksq, occupied) & (self.pieces(us.opposite(), PieceType::Rook)
                | self.pieces(us.opposite(), PieceType::Queen))) == 0
                && (bitboard::bishop_attacks(ksq, occupied) & (self.pieces(us.opposite(), PieceType::Bishop)
                | self.pieces(us.opposite(), PieceType::Queen))) == 0;
        }

        // Castling moves: check that the king doesn't pass through check
        if m.move_type() == MoveType::Castling {
            // In castling, 'to' encodes the rook's square in Stockfish convention.
            // The king destination is G-file (kingside) or C-file (queenside).
            let kingside = to > from;
            let king_to = if kingside {
                Square::new((from as u8 & 0x38) | 6) // G-file
            } else {
                Square::new((from as u8 & 0x38) | 2) // C-file
            };
            let step = if kingside {
                1i8 // Kingside
            } else {
                -1i8 // Queenside
            };

            // Check each square the king passes through (including destination, excluding source)
            let mut sq = Square::new((from as u8 as i8 + step) as u8);
            loop {
                if self.attackers_to(sq, self.occupied()) & self.pieces_by_color(us.opposite()) != 0 {
                    return false;
                }
                if sq == king_to {
                    break;
                }
                sq = Square::new((sq as u8 as i8 + step) as u8);
            }
            return true;
        }

        // King moves
        if self.piece_on(from).piece_type() == PieceType::King {
            return self.attackers_to(to, self.occupied() ^ bitboard::square_bb(from)) & self.pieces_by_color(us.opposite()) == 0;
        }

        // Other moves: legal if the piece is not pinned, or it moves along the pin line
        let blockers = self.state().blockers_for_king[us as usize];
        if blockers & bitboard::square_bb(from) == 0 {
            return true;
        }

        // Pinned piece: must move along the line between king and pinner
        bitboard::aligned(from, to, self.king_square(us))
    }

    /// Check if a move gives check
    #[inline]
    pub fn gives_check(&self, m: Move) -> bool {
        let from = m.from_sq();
        let to = m.to_sq();
        let us = self.side_to_move;
        let them = us.opposite();
        let pt = self.piece_on(from).piece_type();

        // Direct check: moving piece gives check from destination
        if self.state().check_squares[pt as usize] & bitboard::square_bb(to) != 0 {
            return true;
        }

        // Discovered check: moving piece was blocking a sliding attack to enemy king
        let ksq = self.king_square(them);
        if self.state().blockers_for_king[them as usize] & bitboard::square_bb(from) != 0
            && !bitboard::aligned(from, to, ksq)
        {
            return true;
        }

        match m.move_type() {
            MoveType::Normal => false,

            MoveType::Promotion => {
                // Check if promoted piece attacks king
                let promo_pt = m.promotion_type();
                let occ = (self.occupied() ^ bitboard::square_bb(from)) | bitboard::square_bb(to);
                let attacks = match promo_pt {
                    PieceType::Knight => bitboard::knight_attacks(to),
                    PieceType::Bishop => bitboard::bishop_attacks(to, occ),
                    PieceType::Rook => bitboard::rook_attacks(to, occ),
                    PieceType::Queen => bitboard::queen_attacks(to, occ),
                    _ => 0,
                };
                attacks & bitboard::square_bb(ksq) != 0
            }

            MoveType::EnPassant => {
                let capsq = match us {
                    Color::White => Square::new((to as u8).wrapping_sub(8)),
                    Color::Black => Square::new((to as u8).wrapping_add(8)),
                };
                let occ = (self.occupied() ^ bitboard::square_bb(from) ^ bitboard::square_bb(capsq))
                    | bitboard::square_bb(to);

                (bitboard::rook_attacks(ksq, occ) & (self.pieces(us, PieceType::Rook) | self.pieces(us, PieceType::Queen))) != 0
                    || (bitboard::bishop_attacks(ksq, occ) & (self.pieces(us, PieceType::Bishop) | self.pieces(us, PieceType::Queen))) != 0
            }

            MoveType::Castling => {
                // The rook ends up next to the king
                let kingside = to > from;
                let rook_to = if kingside {
                    Square::new((from as u8 & 0x38) | 5)
                } else {
                    Square::new((from as u8 & 0x38) | 3)
                };
                let rook_from = if kingside {
                    Square::new((from as u8 & 0x38) | 7)
                } else {
                    Square::new(from as u8 & 0x38)
                };
                let king_to = if kingside {
                    Square::new((from as u8 & 0x38) | 6)
                } else {
                    Square::new((from as u8 & 0x38) | 2)
                };
                // Compute occupancy after castling
                let occ = (self.occupied() ^ bitboard::square_bb(from) ^ bitboard::square_bb(rook_from))
                    | bitboard::square_bb(king_to) | bitboard::square_bb(rook_to);
                // Rook attacks from its new square
                bitboard::rook_attacks(rook_to, occ) & bitboard::square_bb(ksq) != 0
            }
        }
    }

    /// Make a move on the position
    pub fn do_move(&mut self, m: Move) {
        let us = self.side_to_move;
        let them = us.opposite();
        let from = m.from_sq();
        let to = m.to_sq();
        let pc = self.piece_on(from);
        let pt = pc.piece_type();
        let captured = if m.move_type() == MoveType::EnPassant {
            Piece::make(them, PieceType::Pawn)
        } else {
            self.piece_on(to)
        };

        // 1. Start new key by XORing side
        let mut k = self.state().key ^ self.zobrist.side;

        // 2-3. Copy state and chain
        let mut new_state = self.state().clone();
        new_state.captured_piece = captured;

        // 4. Increment counters
        self.game_ply += 1;
        new_state.rule50 += 1;
        new_state.plies_from_null += 1;

        // Remove old en passant from key
        if new_state.ep_square != Square::None {
            k ^= self.zobrist.enpassant[new_state.ep_square.file() as usize];
            new_state.ep_square = Square::None;
        }

        // Remove old castling rights from key
        k ^= self.zobrist.castling[new_state.castling_rights.0 as usize];

        // 5. Handle castling
        if m.move_type() == MoveType::Castling {
            let kingside = to > from;
            let rook_from = if kingside {
                Square::new((from as u8 & 0x38) | 7) // H-file, same rank
            } else {
                Square::new(from as u8 & 0x38) // A-file, same rank
            };
            let king_to = if kingside {
                Square::new((from as u8 & 0x38) | 6) // G-file
            } else {
                Square::new((from as u8 & 0x38) | 2) // C-file
            };
            let rook_to = if kingside {
                Square::new((from as u8 & 0x38) | 5) // F-file
            } else {
                Square::new((from as u8 & 0x38) | 3) // D-file
            };

            // Remove king and rook
            k ^= self.zobrist.psq[pc as usize][from as u8 as usize];
            k ^= self.zobrist.psq[pc as usize][king_to as u8 as usize];
            let rook_pc = Piece::make(us, PieceType::Rook);
            k ^= self.zobrist.psq[rook_pc as usize][rook_from as u8 as usize];
            k ^= self.zobrist.psq[rook_pc as usize][rook_to as u8 as usize];

            // Update non-pawn keys
            new_state.non_pawn_key[us as usize] ^= self.zobrist.psq[pc as usize][from as u8 as usize];
            new_state.non_pawn_key[us as usize] ^= self.zobrist.psq[pc as usize][king_to as u8 as usize];
            new_state.non_pawn_key[us as usize] ^= self.zobrist.psq[rook_pc as usize][rook_from as u8 as usize];
            new_state.non_pawn_key[us as usize] ^= self.zobrist.psq[rook_pc as usize][rook_to as u8 as usize];

            // Move pieces on board
            self.remove_piece(from);
            self.remove_piece(rook_from);
            // Need to clear the board squares first
            self.board[from as u8 as usize] = Piece::NoPiece;
            self.board[rook_from as u8 as usize] = Piece::NoPiece;
            self.put_piece(pc, king_to);
            self.put_piece(rook_pc, rook_to);

            // Update castling rights
            unsafe {
                new_state.castling_rights.0 &= CASTLING_MASK[from as u8 as usize];
                new_state.castling_rights.0 &= CASTLING_MASK[rook_from as u8 as usize];
            }

            // Castling does NOT reset rule50 (only pawn moves and captures do)

            // Incremental PSQ update for castling
            let psq = evaluate::psq_table();
            new_state.psq_score += psq.table[pc as usize][king_to as u8 as usize]
                - psq.table[pc as usize][from as u8 as usize]
                + psq.table[rook_pc as usize][rook_to as u8 as usize]
                - psq.table[rook_pc as usize][rook_from as u8 as usize];

            // Add new castling rights to key
            k ^= self.zobrist.castling[new_state.castling_rights.0 as usize];

            new_state.key = k;

            self.side_to_move = them;
            self.states.push(new_state);

            // Compute checkers
            let ksq = self.king_square(them);
            self.state_mut().checkers_bb = self.attackers_to(ksq, self.occupied()) & self.pieces_by_color(us);

            self.set_check_info();

            // Detect repetition
            self.detect_repetition();

            return;
        }

        // 6. Handle captures
        if captured != Piece::NoPiece {
            let capsq = if m.move_type() == MoveType::EnPassant {
                match us {
                    Color::White => Square::new((to as u8).wrapping_sub(8)),
                    Color::Black => Square::new((to as u8).wrapping_add(8)),
                }
            } else {
                to
            };

            // Update key for captured piece
            k ^= self.zobrist.psq[captured as usize][capsq as u8 as usize];

            // Update pawn key if pawn captured
            if captured.piece_type() == PieceType::Pawn {
                new_state.pawn_key ^= self.zobrist.psq[captured as usize][capsq as u8 as usize];
            } else {
                new_state.non_pawn_key[them as usize] ^= self.zobrist.psq[captured as usize][capsq as u8 as usize];
                new_state.non_pawn_material[them as usize] -= PIECE_VALUE_MG[captured.piece_type() as usize];
            }

            // Update material key
            let cap_count = self.piece_count[them as usize][captured.piece_type() as usize];
            new_state.material_key ^= self.zobrist.psq[captured as usize][(cap_count - 1) as usize];

            // Incremental PSQ: remove captured piece
            new_state.psq_score -= evaluate::psq_table().table[captured as usize][capsq as u8 as usize];

            // Remove captured piece from board
            self.remove_piece(capsq);

            // Reset rule50
            new_state.rule50 = 0;
        }

        // 7. Update key for moving piece (remove from source)
        k ^= self.zobrist.psq[pc as usize][from as u8 as usize];

        // 8. Update castling rights
        unsafe {
            new_state.castling_rights.0 &= CASTLING_MASK[from as u8 as usize];
            new_state.castling_rights.0 &= CASTLING_MASK[to as u8 as usize];
        }

        // 9. Move piece on board
        self.move_piece(from, to);

        // Incremental PSQ: move piece from→to
        let psq = evaluate::psq_table();
        new_state.psq_score += psq.table[pc as usize][to as u8 as usize]
            - psq.table[pc as usize][from as u8 as usize];

        // 10. Handle pawn specials
        if pt == PieceType::Pawn {
            // Double push: set en passant square
            let push_dist = (to as i8 - from as i8).abs();
            if push_dist == 16 {
                let ep = Square::new(((from as u8) as i8 + if us == Color::White { 8 } else { -8 }) as u8);
                // Only set EP if there's actually an opposing pawn that could capture
                if bitboard::pawn_attacks(us, ep) & self.pieces(them, PieceType::Pawn) != 0 {
                    new_state.ep_square = ep;
                    k ^= self.zobrist.enpassant[ep.file() as usize];
                }
            }

            // Promotion
            if m.move_type() == MoveType::Promotion {
                let promo = m.promotion_type();
                let promo_pc = Piece::make(us, promo);

                // Remove pawn, add promoted piece
                self.remove_piece(to);
                self.put_piece(promo_pc, to);

                // Key: remove pawn at dest, add promoted piece at dest
                k ^= self.zobrist.psq[pc as usize][to as u8 as usize];
                k ^= self.zobrist.psq[promo_pc as usize][to as u8 as usize];

                // Pawn key: remove pawn
                new_state.pawn_key ^= self.zobrist.psq[pc as usize][from as u8 as usize];

                // Non-pawn key: add promoted piece
                new_state.non_pawn_key[us as usize] ^= self.zobrist.psq[promo_pc as usize][to as u8 as usize];

                // Material key update
                new_state.material_key ^= self.zobrist.psq[pc as usize][(self.piece_count[us as usize][PieceType::Pawn as usize]) as usize];
                new_state.material_key ^= self.zobrist.psq[promo_pc as usize][(self.piece_count[us as usize][promo as usize] - 1) as usize];

                // Non-pawn material
                new_state.non_pawn_material[us as usize] += PIECE_VALUE_MG[promo as usize];

                // Incremental PSQ: replace pawn with promoted piece at to
                new_state.psq_score += psq.table[promo_pc as usize][to as u8 as usize]
                    - psq.table[pc as usize][to as u8 as usize];
            } else {
                // Regular pawn move: update pawn key
                new_state.pawn_key ^= self.zobrist.psq[pc as usize][from as u8 as usize];
                new_state.pawn_key ^= self.zobrist.psq[pc as usize][to as u8 as usize];
            }

            // Key: add pawn at dest (already done via move, but we removed from source above)
            if m.move_type() != MoveType::Promotion {
                k ^= self.zobrist.psq[pc as usize][to as u8 as usize];
            }

            new_state.rule50 = 0;
        } else {
            // Non-pawn move: update key (add piece at destination)
            k ^= self.zobrist.psq[pc as usize][to as u8 as usize];

            // Update non-pawn key
            new_state.non_pawn_key[us as usize] ^= self.zobrist.psq[pc as usize][from as u8 as usize];
            new_state.non_pawn_key[us as usize] ^= self.zobrist.psq[pc as usize][to as u8 as usize];
        }

        // Add new castling rights to key
        k ^= self.zobrist.castling[new_state.castling_rights.0 as usize];

        // Set key
        new_state.key = k;

        // Switch side
        self.side_to_move = them;

        // Push state
        self.states.push(new_state);

        // Compute checkers
        let ksq = self.king_square(them);
        self.state_mut().checkers_bb = self.attackers_to(ksq, self.occupied()) & self.pieces_by_color(us);

        // Compute check info
        self.set_check_info();

        // Detect repetition
        self.detect_repetition();
    }

    /// Undo a move on the position
    pub fn undo_move(&mut self, m: Move) {
        self.side_to_move = self.side_to_move.opposite();
        let us = self.side_to_move;

        let from = m.from_sq();
        let to = m.to_sq();

        // Read captured piece BEFORE popping state
        let captured = self.state().captured_piece;

        // Pop state
        self.states.pop();
        self.game_ply -= 1;

        if m.move_type() == MoveType::Castling {
            let kingside = to > from;
            let king_to = if kingside {
                Square::new((from as u8 & 0x38) | 6)
            } else {
                Square::new((from as u8 & 0x38) | 2)
            };
            let rook_from = if kingside {
                Square::new((from as u8 & 0x38) | 7)
            } else {
                Square::new(from as u8 & 0x38)
            };
            let rook_to = if kingside {
                Square::new((from as u8 & 0x38) | 5)
            } else {
                Square::new((from as u8 & 0x38) | 3)
            };

            let king_pc = Piece::make(us, PieceType::King);
            let rook_pc = Piece::make(us, PieceType::Rook);

            self.remove_piece(king_to);
            self.remove_piece(rook_to);
            self.board[king_to as u8 as usize] = Piece::NoPiece;
            self.board[rook_to as u8 as usize] = Piece::NoPiece;
            self.put_piece(king_pc, from);
            self.put_piece(rook_pc, rook_from);
            return;
        }

        if m.move_type() == MoveType::Promotion {
            // Remove promoted piece, put pawn back
            self.remove_piece(to);
            let pawn_pc = Piece::make(us, PieceType::Pawn);
            self.put_piece(pawn_pc, from);
        } else {
            // Move piece back
            self.move_piece(to, from);
        }

        // Restore captured piece
        if captured != Piece::NoPiece {
            let capsq = if m.move_type() == MoveType::EnPassant {
                match us {
                    Color::White => Square::new((to as u8).wrapping_sub(8)),
                    Color::Black => Square::new((to as u8).wrapping_add(8)),
                }
            } else {
                to
            };
            self.put_piece(captured, capsq);
        }
    }

    /// Make a null move
    pub fn do_null_move(&mut self) {
        let mut new_state = self.state().clone();

        // XOR side to key
        new_state.key ^= self.zobrist.side;

        // Remove en passant from key
        if new_state.ep_square != Square::None {
            new_state.key ^= self.zobrist.enpassant[new_state.ep_square.file() as usize];
            new_state.ep_square = Square::None;
        }

        new_state.rule50 += 1;
        new_state.plies_from_null = 0;
        new_state.captured_piece = Piece::NoPiece;

        self.game_ply += 1;
        self.side_to_move = self.side_to_move.opposite();
        self.states.push(new_state);

        // Recompute check info
        self.set_check_info();

        // Repetition is 0 for null moves
        self.state_mut().repetition = 0;
    }

    /// Undo a null move
    pub fn undo_null_move(&mut self) {
        self.states.pop();
        self.side_to_move = self.side_to_move.opposite();
        self.game_ply -= 1;
    }

    /// Detect if the current position is a repetition
    fn detect_repetition(&mut self) {
        let key = self.state().key;
        let rule50 = self.state().rule50;
        let plies = self.state().plies_from_null;

        let end = std::cmp::min(rule50, plies);
        let states_len = self.states.len();

        if end < 4 {
            self.state_mut().repetition = 0;
            return;
        }

        // Check every other state (same side to move)
        let mut cnt = 0;
        let mut i = 4i32;
        while i <= end {
            let idx = states_len as i32 - 1 - i;
            if idx >= 0 {
                let prev_key = self.states[idx as usize].key;
                if prev_key == key {
                    cnt += 1;
                    if cnt >= 2 {
                        self.state_mut().repetition = cnt;
                        return;
                    }
                }
            }
            i += 2;
        }

        self.state_mut().repetition = cnt;
    }

    /// Check if the position has been repeated (for draw detection)
    pub fn has_repeated(&self) -> bool {
        let end = std::cmp::min(self.state().rule50, self.state().plies_from_null);
        let states_len = self.states.len();

        // Walk backwards through states, checking for matching keys
        let mut i = 4i32;
        while i <= end {
            let idx = states_len as i32 - 1 - i;
            if idx >= 0 && self.states[idx as usize].key == self.state().key {
                return true;
            }
            i += 2;
        }
        false
    }

    #[inline]
    pub fn see_ge(&self, m: Move, threshold: Value) -> bool {
        let from = m.from_sq();
        let to = m.to_sq();

        let mut swap = piece_value_for_see(self.piece_on(to).piece_type()) - threshold;
        if swap < 0 { return false; }

        swap = piece_value_for_see(self.piece_on(from).piece_type()) - swap;
        if swap <= 0 { return true; }

        let mut occupied = self.occupied() ^ bitboard::square_bb(from) ^ bitboard::square_bb(to);
        let mut stm = self.side_to_move;
        let mut attackers = self.attackers_to(to, occupied);
        let mut result = true;

        loop {
            stm = stm.opposite();
            let stm_attackers = attackers & self.pieces_by_color(stm);
            if stm_attackers == 0 { break; }

            // Remove pinned pieces (simplified)
            result = !result;

            // Find least valuable attacker
            if let Some((pt, sq)) = self.least_valuable_attacker(stm_attackers, stm) {
                swap = piece_value_for_see(pt) - swap;
                if swap < result as Value { break; }
                occupied ^= bitboard::square_bb(sq);
                // Reveal X-ray attackers
                if pt == PieceType::Pawn || pt == PieceType::Bishop || pt == PieceType::Queen {
                    attackers |= bitboard::bishop_attacks(to, occupied)
                        & (self.pieces_by_type(PieceType::Bishop) | self.pieces_by_type(PieceType::Queen));
                }
                if pt == PieceType::Rook || pt == PieceType::Queen {
                    attackers |= bitboard::rook_attacks(to, occupied)
                        & (self.pieces_by_type(PieceType::Rook) | self.pieces_by_type(PieceType::Queen));
                }
                attackers &= occupied;
            } else {
                break;
            }
        }

        result
    }

    fn least_valuable_attacker(&self, attackers: Bitboard, color: Color) -> Option<(PieceType, Square)> {
        for pt in [PieceType::Pawn, PieceType::Knight, PieceType::Bishop,
                   PieceType::Rook, PieceType::Queen, PieceType::King] {
            let bb = attackers & self.pieces(color, pt);
            if bb != 0 {
                return Some((pt, Square::new(bb.trailing_zeros() as u8)));
            }
        }
        None
    }
}

fn piece_value_for_see(pt: PieceType) -> Value {
    match pt {
        PieceType::Pawn => 208,
        PieceType::Knight => 781,
        PieceType::Bishop => 825,
        PieceType::Rook => 1276,
        PieceType::Queen => 2538,
        PieceType::King => 0,
        _ => 0,
    }
}

fn char_to_piece(ch: char) -> Piece {
    match ch {
        'P' => Piece::WhitePawn,
        'N' => Piece::WhiteKnight,
        'B' => Piece::WhiteBishop,
        'R' => Piece::WhiteRook,
        'Q' => Piece::WhiteQueen,
        'K' => Piece::WhiteKing,
        'p' => Piece::BlackPawn,
        'n' => Piece::BlackKnight,
        'b' => Piece::BlackBishop,
        'r' => Piece::BlackRook,
        'q' => Piece::BlackQueen,
        'k' => Piece::BlackKing,
        _ => Piece::NoPiece,
    }
}
