// Move generation
// See docs/02_generation_de_coups.md

use crate::bitboard::*;
use crate::position::Position;
use crate::types::*;

fn make_move_and_add(list: &mut Vec<ExtMove>, from: Square, to: Square) {
    list.push(ExtMove {
        mv: Move::new(from, to),
        value: 0,
    });
}

fn make_move_typed_and_add(
    list: &mut Vec<ExtMove>,
    from: Square,
    to: Square,
    mt: MoveType,
    promo: PieceType,
) {
    list.push(ExtMove {
        mv: Move::new_with_type(from, to, mt, promo),
        value: 0,
    });
}

/// Generate pawn moves for the given color and generation type.
/// `target` is the mask of destination squares allowed for non-promotion pushes/captures.
fn generate_pawn_moves(
    pos: &Position,
    gen_type: GenType,
    list: &mut Vec<ExtMove>,
    us: Color,
    target: Bitboard,
) {
    let them = us.opposite();
    let empty = pos.empty();
    let enemies = pos.pieces_by_color(them);

    // Direction helpers based on color
    #[allow(clippy::type_complexity)]
    let (shift_up, shift_up_right, shift_up_left): (
        fn(Bitboard) -> Bitboard,
        fn(Bitboard) -> Bitboard,
        fn(Bitboard) -> Bitboard,
    ) = match us {
        Color::White => (shift_north, shift_north_east, shift_north_west),
        Color::Black => (shift_south, shift_south_east, shift_south_west),
    };

    // The rank from which pawns promote and the double-push rank
    let (rank7_bb, rank3_bb): (Bitboard, Bitboard) = match us {
        Color::White => (RANK_7_BB, RANK_3_BB),
        Color::Black => (RANK_2_BB, RANK_6_BB),
    };

    // Direction offset for reconstructing 'from' square from 'to' square
    let (up, up_right, up_left): (i32, i32, i32) = match us {
        Color::White => (NORTH, NORTH_EAST, NORTH_WEST),
        Color::Black => (SOUTH, SOUTH_EAST, SOUTH_WEST),
    };

    let pawns = pos.pieces(us, PieceType::Pawn);
    let pawns_on_7 = pawns & rank7_bb;
    let pawns_not_on_7 = pawns & !rank7_bb;

    // === Promotions (pawns on rank 7) ===
    if pawns_on_7 != 0 {
        // Promotion pushes
        let mut promo_push = shift_up(pawns_on_7) & empty;
        // Promotion captures
        let mut promo_cap_right = shift_up_right(pawns_on_7) & enemies;
        let mut promo_cap_left = shift_up_left(pawns_on_7) & enemies;

        // In EVASIONS mode, filter by target
        if gen_type == GenType::Evasions {
            promo_push &= target;
            promo_cap_right &= target;
            promo_cap_left &= target;
        }

        while promo_push != 0 {
            let to = pop_lsb(&mut promo_push);
            let from = Square::new(((to as u8) as i32 - up) as u8);
            add_promotions(list, from, to, gen_type);
        }
        while promo_cap_right != 0 {
            let to = pop_lsb(&mut promo_cap_right);
            let from = Square::new(((to as u8) as i32 - up_right) as u8);
            add_promotions(list, from, to, gen_type);
        }
        while promo_cap_left != 0 {
            let to = pop_lsb(&mut promo_cap_left);
            let from = Square::new(((to as u8) as i32 - up_left) as u8);
            add_promotions(list, from, to, gen_type);
        }
    }

    // === Non-promotion moves ===
    if gen_type != GenType::Captures || gen_type == GenType::Evasions {
        // Single pushes
        let mut single = shift_up(pawns_not_on_7) & empty;
        // Double pushes (from rank 2/7 through rank 3/6)
        let mut double = shift_up(single & rank3_bb) & empty;

        if gen_type == GenType::Evasions {
            single &= target;
            double &= target;
        } else if gen_type == GenType::Quiets || gen_type == GenType::NonEvasions {
            // no extra filtering needed for quiets/non-evasions beyond empty squares
        }

        while single != 0 {
            let to = pop_lsb(&mut single);
            let from = Square::new(((to as u8) as i32 - up) as u8);
            make_move_and_add(list, from, to);
        }
        while double != 0 {
            let to = pop_lsb(&mut double);
            let from = Square::new(((to as u8) as i32 - up - up) as u8);
            make_move_and_add(list, from, to);
        }
    }

    if gen_type != GenType::Quiets || gen_type == GenType::Evasions {
        // Captures (non-promotion)
        let mut cap_right = shift_up_right(pawns_not_on_7) & enemies;
        let mut cap_left = shift_up_left(pawns_not_on_7) & enemies;

        if gen_type == GenType::Evasions {
            cap_right &= target;
            cap_left &= target;
        }

        while cap_right != 0 {
            let to = pop_lsb(&mut cap_right);
            let from = Square::new(((to as u8) as i32 - up_right) as u8);
            make_move_and_add(list, from, to);
        }
        while cap_left != 0 {
            let to = pop_lsb(&mut cap_left);
            let from = Square::new(((to as u8) as i32 - up_left) as u8);
            make_move_and_add(list, from, to);
        }
    }

    // === En passant ===
    if pos.state().ep_square != Square::None {
        let ep_sq = pos.state().ep_square;

        // In evasions, only generate EP if the EP square is in the target
        // or the captured pawn is the checker
        if gen_type == GenType::Evasions {
            // EP square is where the pawn lands; the captured pawn is on the same rank as our pawn
            // For white: ep_sq is on rank 6, captured pawn is on rank 5 (ep_sq - 8)
            // For black: ep_sq is on rank 3, captured pawn is on rank 4 (ep_sq + 8)
            let captured_pawn_sq = match us {
                Color::White => Square::new((ep_sq as u8).wrapping_sub(8)),
                Color::Black => Square::new((ep_sq as u8).wrapping_add(8)),
            };
            // Only allow EP if target includes ep_sq or the captured pawn square
            if (target & (square_bb(ep_sq) | square_bb(captured_pawn_sq))) == 0 {
                return;
            }
        }

        // Find our pawns that can capture en passant
        let mut ep_pawns = pawns_not_on_7 & pawn_attacks(them, ep_sq);
        while ep_pawns != 0 {
            let from = pop_lsb(&mut ep_pawns);
            make_move_typed_and_add(
                list,
                from,
                ep_sq,
                MoveType::EnPassant,
                PieceType::Knight, // dummy, won't be used for EP
            );
        }
    }
}

/// Add promotion moves. In CAPTURES mode only queen promotion; in QUIETS only under-promotions;
/// otherwise all four.
fn add_promotions(list: &mut Vec<ExtMove>, from: Square, to: Square, gen_type: GenType) {
    match gen_type {
        GenType::Captures => {
            // Only queen promotion
            make_move_typed_and_add(list, from, to, MoveType::Promotion, PieceType::Queen);
        }
        GenType::Quiets => {
            // Under-promotions only
            make_move_typed_and_add(list, from, to, MoveType::Promotion, PieceType::Rook);
            make_move_typed_and_add(list, from, to, MoveType::Promotion, PieceType::Bishop);
            make_move_typed_and_add(list, from, to, MoveType::Promotion, PieceType::Knight);
        }
        _ => {
            // All four promotions (Evasions, NonEvasions, Legal)
            make_move_typed_and_add(list, from, to, MoveType::Promotion, PieceType::Queen);
            make_move_typed_and_add(list, from, to, MoveType::Promotion, PieceType::Rook);
            make_move_typed_and_add(list, from, to, MoveType::Promotion, PieceType::Bishop);
            make_move_typed_and_add(list, from, to, MoveType::Promotion, PieceType::Knight);
        }
    }
}

/// Generate moves for a specific piece type (not pawns).
fn generate_piece_moves(
    pos: &Position,
    pt: PieceType,
    list: &mut Vec<ExtMove>,
    us: Color,
    target: Bitboard,
) {
    let occupied = pos.occupied();
    let mut pieces = pos.pieces(us, pt);

    while pieces != 0 {
        let from = pop_lsb(&mut pieces);

        let attacks = match pt {
            PieceType::Knight => knight_attacks(from),
            PieceType::Bishop => bishop_attacks(from, occupied),
            PieceType::Rook => rook_attacks(from, occupied),
            PieceType::Queen => queen_attacks(from, occupied),
            PieceType::King => king_attacks(from),
            _ => 0,
        };

        let mut moves = attacks & target;
        while moves != 0 {
            let to = pop_lsb(&mut moves);
            make_move_and_add(list, from, to);
        }
    }
}

/// Generate castling moves.
fn generate_castling(pos: &Position, list: &mut Vec<ExtMove>, us: Color) {
    if pos.in_check() {
        return;
    }

    let castling_rights = pos.state().castling_rights;
    let king_sq = pos.king_square(us);
    let occupied = pos.occupied();

    let castlings: &[(CastlingRights, Square, Square, &[Square])] = match us {
        Color::White => &[
            // King-side: king on e1, rook on h1. Path: f1, g1 must be empty.
            // King passes through f1, g1 -- those must not be attacked.
            (
                CastlingRights::WHITE_OO,
                Square::E1,
                Square::H1,
                &[Square::F1, Square::G1],
            ),
            // Queen-side: king on e1, rook on a1. Path: b1, c1, d1 must be empty.
            // King passes through d1, c1 -- those must not be attacked.
            (
                CastlingRights::WHITE_OOO,
                Square::E1,
                Square::A1,
                &[Square::D1, Square::C1, Square::B1],
            ),
        ],
        Color::Black => &[
            (
                CastlingRights::BLACK_OO,
                Square::E8,
                Square::H8,
                &[Square::F8, Square::G8],
            ),
            (
                CastlingRights::BLACK_OOO,
                Square::E8,
                Square::A8,
                &[Square::D8, Square::C8, Square::B8],
            ),
        ],
    };

    let them = us.opposite();

    for &(right, expected_king_sq, rook_sq, path) in castlings {
        if !castling_rights.has(right) {
            continue;
        }
        if king_sq != expected_king_sq {
            continue;
        }
        // Check rook is present
        if pos.piece_on(rook_sq) != Piece::make(us, PieceType::Rook) {
            continue;
        }
        // Check path is clear
        let mut path_clear = true;
        for &sq in path {
            if occupied & square_bb(sq) != 0 {
                path_clear = false;
                break;
            }
        }
        if !path_clear {
            continue;
        }
        // Check king does not pass through attacked squares
        // King passes through first 2 squares of path for both sides
        let king_path = &path[..2.min(path.len())];
        let mut safe = true;
        for &sq in king_path {
            if is_attacked_by(pos, sq, them) {
                safe = false;
                break;
            }
        }
        if !safe {
            continue;
        }

        // Encode castling: from = king square, to = rook square (Stockfish convention)
        make_move_typed_and_add(
            list,
            king_sq,
            rook_sq,
            MoveType::Castling,
            PieceType::Knight, // dummy
        );
    }
}

/// Check if a square is attacked by a given color.
fn is_attacked_by(pos: &Position, sq: Square, attacker_color: Color) -> bool {
    let occupied = pos.occupied();
    // Pawn attacks
    if pawn_attacks(attacker_color.opposite(), sq) & pos.pieces(attacker_color, PieceType::Pawn)
        != 0
    {
        return true;
    }
    // Knight attacks
    if knight_attacks(sq) & pos.pieces(attacker_color, PieceType::Knight) != 0 {
        return true;
    }
    // King attacks
    if king_attacks(sq) & pos.pieces(attacker_color, PieceType::King) != 0 {
        return true;
    }
    // Bishop/Queen attacks
    if bishop_attacks(sq, occupied)
        & (pos.pieces(attacker_color, PieceType::Bishop)
            | pos.pieces(attacker_color, PieceType::Queen))
        != 0
    {
        return true;
    }
    // Rook/Queen attacks
    if rook_attacks(sq, occupied)
        & (pos.pieces(attacker_color, PieceType::Rook)
            | pos.pieces(attacker_color, PieceType::Queen))
        != 0
    {
        return true;
    }

    false
}

/// Generate evasion moves (when in check).
fn generate_evasions(pos: &Position, list: &mut Vec<ExtMove>) {
    let us = pos.side_to_move;
    let them = us.opposite();
    let king_sq = pos.king_square(us);
    let checkers = pos.checkers();
    let occupied = pos.occupied();

    // King moves: move king to non-attacked squares
    let mut king_moves = king_attacks(king_sq) & !pos.pieces_by_color(us);
    while king_moves != 0 {
        let to = pop_lsb(&mut king_moves);
        // Check that destination is not attacked (with king removed from occupancy)
        let occ_no_king = occupied ^ square_bb(king_sq);
        if pos.attackers_to(to, occ_no_king) & pos.pieces_by_color(them) == 0 {
            make_move_and_add(list, king_sq, to);
        }
    }

    // Double check: only king moves
    if more_than_one(checkers) {
        return;
    }

    // Single check: can also block or capture the checker
    let checker_sq = Square::new(checkers.trailing_zeros() as u8);

    // Target: squares between king and checker (for interposition) + checker square (for capture)
    let between = unsafe { BETWEEN_BB[king_sq as u8 as usize][checker_sq as u8 as usize] };
    let target = between | square_bb(checker_sq);

    // Generate non-king piece moves with restricted target
    generate_pawn_moves(pos, GenType::Evasions, list, us, target);
    generate_piece_moves(pos, PieceType::Knight, list, us, target);
    generate_piece_moves(pos, PieceType::Bishop, list, us, target);
    generate_piece_moves(pos, PieceType::Rook, list, us, target);
    generate_piece_moves(pos, PieceType::Queen, list, us, target);
}

/// Main move generation entry point.
pub fn generate_moves(pos: &Position, gen_type: GenType, list: &mut Vec<ExtMove>) {
    match gen_type {
        GenType::Legal => {
            generate_legal(pos, list);
        }
        GenType::Evasions => {
            generate_evasions(pos, list);
        }
        _ => {
            let us = pos.side_to_move;
            let them = us.opposite();

            let target = match gen_type {
                GenType::Captures => pos.pieces_by_color(them),
                GenType::Quiets => pos.empty(),
                GenType::NonEvasions => !pos.pieces_by_color(us),
                _ => unreachable!(),
            };

            generate_pawn_moves(pos, gen_type, list, us, target);
            generate_piece_moves(pos, PieceType::Knight, list, us, target);
            generate_piece_moves(pos, PieceType::Bishop, list, us, target);
            generate_piece_moves(pos, PieceType::Rook, list, us, target);
            generate_piece_moves(pos, PieceType::Queen, list, us, target);

            if gen_type != GenType::Captures {
                // King moves (non-captures are quiets, captures handled separately)
                generate_piece_moves(pos, PieceType::King, list, us, target);
                generate_castling(pos, list, us);
            } else {
                // In captures mode, also generate king captures
                generate_piece_moves(pos, PieceType::King, list, us, target);
            }
        }
    }
}

/// Generate all legal moves.
pub fn generate_legal(pos: &Position, list: &mut Vec<ExtMove>) {
    let mut pseudo = Vec::new();
    if pos.in_check() {
        generate_evasions(pos, &mut pseudo);
    } else {
        generate_moves(pos, GenType::NonEvasions, &mut pseudo);
    }

    let us = pos.side_to_move;
    let king_sq = pos.king_square(us);
    let them = us.opposite();
    let pinned = pos.state().blockers_for_king[us as usize] & pos.pieces_by_color(us);

    for ext in pseudo {
        let m = ext.mv;

        if !is_legal(pos, m, us, king_sq, them, pinned) {
            continue;
        }

        list.push(ext);
    }
}

/// Generate legal moves using do/undo to validate (slower but correct).
/// Used when is_legal may have edge cases.
pub fn generate_legal_safe(pos: &mut Position, list: &mut Vec<ExtMove>) {
    let mut pseudo = Vec::new();
    if pos.in_check() {
        generate_evasions(pos, &mut pseudo);
    } else {
        generate_moves(pos, GenType::NonEvasions, &mut pseudo);
    }

    let us = pos.side_to_move;

    for ext in pseudo {
        let m = ext.mv;
        pos.do_move(m);
        // After do_move, the side to move has changed. Check if the side that
        // just moved (us) left their king in check — if so, the move is illegal.
        let ksq = pos.king_square(us);
        let them = us.opposite();
        let in_check = pos.attackers_to(ksq, pos.occupied()) & pos.pieces_by_color(them) != 0;
        pos.undo_move(m);
        if !in_check {
            list.push(ext);
        }
    }
}

/// Check if a pseudo-legal move is legal.
fn is_legal(
    pos: &Position,
    m: Move,
    us: Color,
    king_sq: Square,
    them: Color,
    pinned: Bitboard,
) -> bool {
    let from = m.from_sq();
    let to = m.to_sq();

    // En passant: special check for horizontal pin
    if m.move_type() == MoveType::EnPassant {
        let captured_sq = match us {
            Color::White => Square::new((to as u8).wrapping_sub(8)),
            Color::Black => Square::new((to as u8).wrapping_add(8)),
        };
        // Remove both the moving pawn and captured pawn, add pawn at destination
        let occ = (pos.occupied() ^ square_bb(from) ^ square_bb(captured_sq)) | square_bb(to);
        // Check if king is attacked in this new occupancy
        let rook_queen =
            pos.pieces(them, PieceType::Rook) | pos.pieces(them, PieceType::Queen);
        let bishop_queen =
            pos.pieces(them, PieceType::Bishop) | pos.pieces(them, PieceType::Queen);
        if rook_attacks(king_sq, occ) & rook_queen != 0 {
            return false;
        }
        if bishop_attacks(king_sq, occ) & bishop_queen != 0 {
            return false;
        }
        return true;
    }

    // Castling: we already checked path safety during generation
    if m.move_type() == MoveType::Castling {
        return true;
    }

    // King moves: check if destination is safe
    if from == king_sq {
        let occ = pos.occupied() ^ square_bb(from);
        return pos.attackers_to(to, occ) & pos.pieces_by_color(them) == 0;
    }

    // Non-king, non-pinned piece: always legal if pseudo-legal
    if pinned & square_bb(from) == 0 {
        return true;
    }

    // Pinned piece: can only move along the pin line
    let line = unsafe { LINE_BB[king_sq as u8 as usize][from as u8 as usize] };
    line & square_bb(to) != 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bitboard;

    fn init_and_pos(fen: &str) -> Position {
        bitboard::init();
        let mut pos = Position::new();
        pos.set_fen(fen);
        pos
    }

    #[test]
    fn test_startpos_legal_moves() {
        let pos = init_and_pos("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
        let mut list = Vec::new();
        generate_legal(&pos, &mut list);
        // Starting position has 20 legal moves
        assert_eq!(list.len(), 20, "Starting position should have 20 legal moves, got {}", list.len());
    }

    #[test]
    fn test_startpos_black_legal_moves() {
        let pos = init_and_pos("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1");
        let mut list = Vec::new();
        generate_legal(&pos, &mut list);
        // Black should have 20 legal moves from this position
        assert_eq!(list.len(), 20, "Black should have 20 legal moves, got {}", list.len());
    }

    #[test]
    fn test_captures_gen() {
        let pos = init_and_pos("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
        let mut list = Vec::new();
        generate_moves(&pos, GenType::Captures, &mut list);
        // No captures possible in start position
        assert_eq!(list.len(), 0);
    }

    #[test]
    fn test_position_with_captures() {
        let pos = init_and_pos("rnbqkbnr/ppp1pppp/8/3p4/4P3/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 2");
        let mut list = Vec::new();
        generate_moves(&pos, GenType::Captures, &mut list);
        // e4xd5 is a capture, plus queen promotion captures (none here)
        // Also en passant is not relevant here (d6 is EP square but no white pawn can take it)
        assert!(list.len() >= 1, "Should have at least 1 capture (exd5), got {}", list.len());
    }

    #[test]
    fn test_promotion_generation() {
        let pos = init_and_pos("8/P7/8/8/8/8/8/4K2k w - - 0 1");
        let mut list = Vec::new();
        generate_legal(&pos, &mut list);
        // Pawn on a7 can promote: a8=Q, a8=R, a8=B, a8=N (4 moves)
        // King has moves too
        let promo_moves: Vec<_> = list.iter().filter(|m| m.mv.move_type() == MoveType::Promotion).collect();
        assert_eq!(promo_moves.len(), 4, "Should have 4 promotion moves, got {}", promo_moves.len());
    }

    #[test]
    fn test_en_passant() {
        // White pawn on e5, black just played d7-d5
        let pos = init_and_pos("rnbqkbnr/ppp1pppp/8/3pP3/8/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 3");
        let mut list = Vec::new();
        generate_legal(&pos, &mut list);
        let ep_moves: Vec<_> = list.iter().filter(|m| m.mv.move_type() == MoveType::EnPassant).collect();
        assert_eq!(ep_moves.len(), 1, "Should have 1 en passant move, got {}", ep_moves.len());
    }

    #[test]
    fn test_castling() {
        // Position where white can castle both sides
        let pos = init_and_pos("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R3K2R w KQkq - 0 1");
        let mut list = Vec::new();
        generate_legal(&pos, &mut list);
        let castle_moves: Vec<_> = list.iter().filter(|m| m.mv.move_type() == MoveType::Castling).collect();
        assert_eq!(castle_moves.len(), 2, "Should have 2 castling moves, got {}", castle_moves.len());
    }

    #[test]
    fn test_in_check_evasions() {
        // White king on e1, black queen on e8 giving check, no other pieces except black king
        let pos = init_and_pos("4k3/8/8/8/8/8/8/4K3 w - - 0 1");
        let mut list = Vec::new();
        generate_legal(&pos, &mut list);
        // King vs King, no check, king should have 5 moves
        assert_eq!(list.len(), 5, "King should have 5 moves, got {}", list.len());
    }

    #[test]
    fn test_check_evasion() {
        // White king on e1 with black rook on e8 giving check
        let mut pos = init_and_pos("4k3/8/8/8/8/8/8/4K3 w - - 0 1");
        // Manually place a black rook
        pos.put_piece(Piece::BlackRook, Square::E2);
        // Update checkers
        let king_sq = pos.king_square(Color::White);
        let checkers = pos.attackers_to(king_sq, pos.occupied()) & pos.pieces_by_color(Color::Black);
        pos.state_mut().checkers_bb = checkers;

        let mut list = Vec::new();
        generate_legal(&pos, &mut list);
        // King must evade; should have some moves
        assert!(list.len() > 0, "Should have evasion moves");
    }

    #[test]
    fn test_double_check() {
        // Double check: only king moves allowed
        // Ke1, black Rb1 and Bd3 both giving check (contrived)
        let pos = init_and_pos("4k3/8/8/8/8/3b4/8/1r2K3 w - - 0 1");
        // Need to set checkers
        let mut pos = pos;
        let king_sq = pos.king_square(Color::White);
        let checkers = pos.attackers_to(king_sq, pos.occupied()) & pos.pieces_by_color(Color::Black);
        pos.state_mut().checkers_bb = checkers;

        let mut list = Vec::new();
        generate_legal(&pos, &mut list);
        // Only king moves should be generated
        for ext in &list {
            assert_eq!(ext.mv.from_sq(), king_sq, "In double check, only king should move");
        }
    }

    #[test]
    fn test_pinned_piece_cannot_move_off_pin_line() {
        // White Ke1, White Rd1, Black Qa1 - rook is pinned along rank 1
        let mut pos = init_and_pos("4k3/8/8/8/8/8/8/q2RK3 w - - 0 1");
        // Set blockers_for_king
        let king_sq = pos.king_square(Color::White);
        // Compute pinned pieces manually
        let them = Color::Black;
        let us = Color::White;
        let snipers = (bitboard::rook_attacks(king_sq, 0) &
            (pos.pieces(them, PieceType::Rook) | pos.pieces(them, PieceType::Queen)))
            | (bitboard::bishop_attacks(king_sq, 0) &
            (pos.pieces(them, PieceType::Bishop) | pos.pieces(them, PieceType::Queen)));
        let mut blockers = 0u64;
        let mut s = snipers;
        while s != 0 {
            let sniper_sq = pop_lsb(&mut s);
            let between = unsafe { BETWEEN_BB[king_sq as u8 as usize][sniper_sq as u8 as usize] };
            let blockers_between = between & pos.occupied();
            if popcount(blockers_between) == 1 {
                blockers |= blockers_between;
            }
        }
        pos.state_mut().blockers_for_king[us as usize] = blockers;

        let mut list = Vec::new();
        generate_legal(&pos, &mut list);

        // Rook on d1 is pinned along rank 1, can only move on rank 1 (a1 capture, b1, c1)
        let rook_moves: Vec<_> = list.iter()
            .filter(|m| m.mv.from_sq() == Square::D1)
            .collect();
        for m in &rook_moves {
            assert_eq!(m.mv.to_sq().rank(), 0, "Pinned rook should only move along rank 1");
        }
        // Should be able to capture queen on a1, and move to b1, c1
        assert_eq!(rook_moves.len(), 3, "Pinned rook should have 3 moves along pin line, got {}", rook_moves.len());
    }
}
