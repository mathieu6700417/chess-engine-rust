// Move ordering / Move picker
// See docs/04_ordre_des_coups.md

use crate::bitboard::square_bb;
use crate::history::*;
use crate::movegen::generate_moves;
use crate::position::Position;
use crate::types::*;

/// Stages for move generation in different search contexts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
enum Stage {
    // Normal search stages
    MainTT,
    CaptureInit,
    GoodCapture,
    Refutation,    // killer1, killer2, countermove
    QuietInit,
    GoodQuiet,
    BadCapture,
    BadQuiet,

    // Evasion stages
    EvasionTT,
    EvasionInit,
    Evasion,

    // ProbCut stages
    ProbCutTT,
    ProbCutInit,
    ProbCut,

    // Quiescence search stages
    QSearchTT,
    QCaptureInit,
    QCapture,
}

/// Partial insertion sort: only moves with score >= threshold are sorted.
fn partial_insertion_sort(moves: &mut [ExtMove], threshold: i32) {
    let len = moves.len();
    for i in 1..len {
        if moves[i].value >= threshold {
            let tmp = moves[i];
            let mut j = i;
            while j > 0 && moves[j - 1].value < tmp.value {
                moves[j] = moves[j - 1];
                j -= 1;
            }
            moves[j] = tmp;
        }
    }
}

/// Pick the move with the highest score from moves[cur..len] and swap it to moves[cur].
fn pick_best(moves: &mut MoveList, cur: usize) -> ExtMove {
    let mut best_idx = cur;
    for i in (cur + 1)..moves.len() {
        if moves[i].value > moves[best_idx].value {
            best_idx = i;
        }
    }
    moves.swap(cur, best_idx);
    moves[cur]
}

/// Score a capture move.
#[inline]
fn score_capture(pos: &Position, m: Move, capture_history: &CapturePieceToHistory) -> i32 {
    let to = m.to_sq();
    let piece = pos.piece_on(m.from_sq());
    let captured_pt = if m.move_type() == MoveType::EnPassant {
        PieceType::Pawn
    } else {
        pos.piece_on(to).piece_type()
    };

    let captured_value = PIECE_VALUE_MG[captured_pt as usize];
    let hist = capture_history[piece as usize][to as u8 as usize][captured_pt as usize];

    hist + 7 * captured_value
}

/// Score a quiet move using composite history.
#[inline]
fn score_quiet(
    pos: &Position,
    m: Move,
    main_history: &ButterflyHistory,
    cont_hists: &[Option<&PieceToHistory>; 6],
    pawn_history: Option<&PawnHistoryTable>,
    low_ply_history: Option<&LowPlyHistory>,
    ply: i32,
) -> i32 {
    let to = m.to_sq();
    let piece = pos.piece_on(m.from_sq());
    let us = pos.side_to_move;

    let move_idx = m.raw() as usize;

    // 2 * mainHistory[color][move]
    let mut score = 2 * main_history[us as usize][move_idx];

    // Continuation histories (skip index 4)
    for &idx in &CONT_HIST_INDICES {
        if let Some(ch) = cont_hists[idx] {
            score += ch[piece as usize][to as u8 as usize];
        }
    }

    // PawnHistory: 2 * pawnHistory[pawn_key % SIZE][piece][dest]
    if let Some(ph) = pawn_history {
        let pawn_key_idx = (pos.state().pawn_key as usize) % PAWN_HISTORY_SIZE;
        score += 2 * ph[pawn_key_idx][piece as usize][to as u8 as usize];
    }

    // LowPlyHistory: 8 * lowPlyHistory[ply][move] / (1 + ply)
    if let Some(lph) = low_ply_history {
        if ply < 5 {
            score += 8 * lph[ply as usize][move_idx] / (1 + ply);
        }
    }

    // Check bonus: +16384 if dest is a check square and SEE >= -75
    let pt = piece.piece_type();
    let check_squares = pos.state().check_squares[pt as usize];
    if check_squares & square_bb(to) != 0
        && pos.see_ge(m, -75)
    {
        score += 16384;
    }

    score
}

/// Score an evasion move.
#[inline]
fn score_evasion(
    pos: &Position,
    m: Move,
    main_history: &ButterflyHistory,
    cont_hists: &[Option<&PieceToHistory>; 6],
) -> i32 {
    let to = m.to_sq();
    let captured = pos.piece_on(to);

    if captured != Piece::NoPiece || m.move_type() == MoveType::EnPassant {
        let captured_pt = if m.move_type() == MoveType::EnPassant {
            PieceType::Pawn
        } else {
            captured.piece_type()
        };
        PIECE_VALUE_MG[captured_pt as usize] + (1 << 28)
    } else {
        let piece = pos.piece_on(m.from_sq());
        let us = pos.side_to_move;
        let move_idx = m.raw() as usize;

        let mut score = main_history[us as usize][move_idx];
        if let Some(ch) = cont_hists[0] {
            score += ch[piece as usize][to as u8 as usize];
        }
        score
    }
}

/// MovePicker implements staged move generation for the search.
///
/// Does NOT hold a reference to Position — pos is passed to next_move() instead.
/// This avoids borrow checker conflicts with do_move/undo_move in the search.
pub struct MovePicker<'a> {
    stage: Stage,
    tt_move: Move,
    depth: Depth,
    threshold: Value,
    ply: i32,

    // History tables (references)
    main_history: &'a ButterflyHistory,
    capture_history: &'a CapturePieceToHistory,
    cont_hists: [Option<&'a PieceToHistory>; 6],
    pawn_history: Option<&'a PawnHistoryTable>,
    low_ply_history: Option<&'a LowPlyHistory>,

    // Refutation moves (killers + countermove)
    refutations: [Move; 3], // [killer1, killer2, countermove]
    refutation_cur: usize,

    // Move lists
    moves: MoveList,
    bad_captures: SmallMoveList,
    cur: usize,
    bad_capture_cur: usize,
    bad_quiet_start: usize,
    skip_quiet_moves: bool,
}

impl<'a> MovePicker<'a> {
    /// Create a MovePicker for normal search.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        pos: &Position,
        tt_move: Move,
        depth: Depth,
        ply: i32,
        main_history: &'a ButterflyHistory,
        capture_history: &'a CapturePieceToHistory,
        cont_hists: [Option<&'a PieceToHistory>; 6],
        pawn_history: &'a PawnHistoryTable,
        low_ply_history: &'a LowPlyHistory,
        killers: [Move; 2],
        countermove: Move,
    ) -> Self {
        let stage = if tt_move != Move::NONE && tt_move.is_ok() {
            Stage::MainTT
        } else {
            Stage::CaptureInit
        };
        let _ = pos; // only used for validation in debug builds

        MovePicker {
            stage,
            tt_move,
            depth,
            threshold: 0,
            ply,
            main_history,
            capture_history,
            cont_hists,
            pawn_history: Some(pawn_history),
            low_ply_history: Some(low_ply_history),
            refutations: [killers[0], killers[1], countermove],
            refutation_cur: 0,
            moves: MoveList::new(),
            bad_captures: SmallMoveList::new(),
            cur: 0,
            bad_capture_cur: 0,
            bad_quiet_start: 0,
            skip_quiet_moves: false,
        }
    }

    /// Create a MovePicker for quiescence search.
    pub fn new_quiescence(
        _pos: &Position,
        tt_move: Move,
        main_history: &'a ButterflyHistory,
        capture_history: &'a CapturePieceToHistory,
    ) -> Self {
        let stage = if tt_move != Move::NONE && tt_move.is_ok() {
            Stage::QSearchTT
        } else {
            Stage::QCaptureInit
        };

        MovePicker {
            stage,
            tt_move,
            depth: 0,
            threshold: 0,
            ply: 0,
            main_history,
            capture_history,
            cont_hists: [None; 6],
            pawn_history: None,
            low_ply_history: None,
            refutations: [Move::NONE; 3],
            refutation_cur: 0,
            moves: MoveList::new(),
            bad_captures: SmallMoveList::new(),
            cur: 0,
            bad_capture_cur: 0,
            bad_quiet_start: 0,
            skip_quiet_moves: false,
        }
    }

    /// Create a MovePicker for evasion search (when in check).
    pub fn new_evasion(
        _pos: &Position,
        tt_move: Move,
        main_history: &'a ButterflyHistory,
        capture_history: &'a CapturePieceToHistory,
        cont_hists: [Option<&'a PieceToHistory>; 6],
    ) -> Self {
        let stage = if tt_move != Move::NONE && tt_move.is_ok() {
            Stage::EvasionTT
        } else {
            Stage::EvasionInit
        };

        MovePicker {
            stage,
            tt_move,
            depth: 0,
            threshold: 0,
            ply: 0,
            main_history,
            capture_history,
            cont_hists,
            pawn_history: None,
            low_ply_history: None,
            refutations: [Move::NONE; 3],
            refutation_cur: 0,
            moves: MoveList::new(),
            bad_captures: SmallMoveList::new(),
            cur: 0,
            bad_capture_cur: 0,
            bad_quiet_start: 0,
            skip_quiet_moves: false,
        }
    }

    /// Create a MovePicker for ProbCut (captures with SEE >= threshold).
    pub fn new_probcut(
        pos: &Position,
        tt_move: Move,
        threshold: Value,
        capture_history: &'a CapturePieceToHistory,
    ) -> Self {
        let stage = if tt_move != Move::NONE
            && tt_move.is_ok()
            && pos.see_ge(tt_move, threshold)
        {
            Stage::ProbCutTT
        } else {
            Stage::ProbCutInit
        };

        static EMPTY_BUTTERFLY: ButterflyHistory = [[0; 65536]; 2];

        MovePicker {
            stage,
            tt_move,
            depth: 0,
            threshold,
            ply: 0,
            main_history: &EMPTY_BUTTERFLY,
            capture_history,
            cont_hists: [None; 6],
            pawn_history: None,
            low_ply_history: None,
            refutations: [Move::NONE; 3],
            refutation_cur: 0,
            moves: MoveList::new(),
            bad_captures: SmallMoveList::new(),
            cur: 0,
            bad_capture_cur: 0,
            bad_quiet_start: 0,
            skip_quiet_moves: false,
        }
    }

    /// Skip the TT move if it appears in the move list.
    fn remove_tt_move(&mut self, start: usize) {
        if self.tt_move == Move::NONE {
            return;
        }
        for i in start..self.moves.len() {
            if self.moves[i].mv == self.tt_move {
                let last = self.moves.len() - 1;
                self.moves[i] = self.moves[last];
                self.moves.pop();
                return;
            }
        }
    }

    /// Remove refutation moves (killers + countermove) from the move list.
    fn remove_refutation_moves(&mut self, start: usize) {
        for r in &self.refutations {
            if *r == Move::NONE || *r == self.tt_move {
                continue;
            }
            for i in start..self.moves.len() {
                if self.moves[i].mv == *r {
                    let last = self.moves.len() - 1;
                    self.moves[i] = self.moves[last];
                    self.moves.pop();
                    break;
                }
            }
        }
    }

    /// Return the next move to try, or None if no more moves.
    /// pos must be passed each call (not stored, to avoid borrow issues).
    pub fn next_move(&mut self, pos: &Position) -> Option<Move> {
        loop {
            match self.stage {
                // ============================================================
                // Normal search
                // ============================================================
                Stage::MainTT => {
                    self.stage = Stage::CaptureInit;
                    return Some(self.tt_move);
                }

                Stage::CaptureInit => {
                    let start = self.moves.len();
                    generate_moves(pos, GenType::Captures, &mut self.moves);
                    self.remove_tt_move(start);
                    for i in start..self.moves.len() {
                        let m = self.moves[i].mv;
                        self.moves[i].value = score_capture(pos, m, self.capture_history);
                    }
                    self.cur = start;
                    self.stage = Stage::GoodCapture;
                }

                Stage::GoodCapture => {
                    if self.cur < self.moves.len() {
                        let ext = pick_best(&mut self.moves, self.cur);
                        self.cur += 1;
                        let m = ext.mv;
                        let score = ext.value;

                        if pos.see_ge(m, -score / 18) {
                            return Some(m);
                        } else {
                            self.bad_captures.push(ext);
                        }
                    } else if self.skip_quiet_moves {
                        self.stage = Stage::BadCapture;
                    } else {
                        self.refutation_cur = 0;
                        self.stage = Stage::Refutation;
                    }
                }

                Stage::Refutation => {
                    while self.refutation_cur < 3 {
                        let m = self.refutations[self.refutation_cur];
                        self.refutation_cur += 1;

                        // Skip invalid, duplicate (tt_move), capture moves (already tried),
                        // and moves that duplicate other refutations already returned
                        if m == Move::NONE || !m.is_ok() || m == self.tt_move {
                            continue;
                        }
                        // Skip if this refutation is a duplicate of an earlier one
                        let idx = self.refutation_cur - 1;
                        let is_dup = (0..idx).any(|j| self.refutations[j] == m);
                        if is_dup {
                            continue;
                        }
                        // Only return quiet refutations here; captures were already tried
                        let captured = pos.piece_on(m.to_sq());
                        if captured != Piece::NoPiece || m.move_type() == MoveType::EnPassant {
                            continue;
                        }
                        return Some(m);
                    }
                    self.stage = Stage::QuietInit;
                }

                Stage::QuietInit => {
                    let start = self.moves.len();
                    generate_moves(pos, GenType::Quiets, &mut self.moves);
                    self.remove_tt_move(start);
                    self.remove_refutation_moves(start);
                    for i in start..self.moves.len() {
                        let m = self.moves[i].mv;
                        self.moves[i].value = score_quiet(
                            pos, m, self.main_history, &self.cont_hists,
                            self.pawn_history, self.low_ply_history, self.ply,
                        );
                    }
                    let sort_threshold = -3560 * self.depth;
                    if self.moves.len() > start {
                        {
                            let len = self.moves.len;
                            partial_insertion_sort(&mut self.moves.buf_mut()[start..len], sort_threshold);
                        }
                    }
                    self.cur = start;
                    self.stage = Stage::GoodQuiet;
                }

                Stage::GoodQuiet => {
                    if self.cur < self.moves.len() {
                        let ext = self.moves[self.cur];
                        self.cur += 1;

                        if ext.value > -14000 {
                            return Some(ext.mv);
                        } else {
                            self.bad_quiet_start = self.cur - 1;
                            self.stage = Stage::BadCapture;
                        }
                    } else {
                        self.bad_quiet_start = self.moves.len();
                        self.stage = Stage::BadCapture;
                    }
                }

                Stage::BadCapture => {
                    if self.bad_capture_cur < self.bad_captures.len() {
                        let ext = self.bad_captures[self.bad_capture_cur];
                        self.bad_capture_cur += 1;
                        return Some(ext.mv);
                    }
                    self.stage = Stage::BadQuiet;
                }

                Stage::BadQuiet => {
                    if self.bad_quiet_start < self.moves.len() {
                        let ext = self.moves[self.bad_quiet_start];
                        self.bad_quiet_start += 1;
                        return Some(ext.mv);
                    }
                    return None;
                }

                // ============================================================
                // Evasion
                // ============================================================
                Stage::EvasionTT => {
                    self.stage = Stage::EvasionInit;
                    return Some(self.tt_move);
                }

                Stage::EvasionInit => {
                    let start = self.moves.len();
                    generate_moves(pos, GenType::Evasions, &mut self.moves);
                    self.remove_tt_move(start);
                    for i in start..self.moves.len() {
                        let m = self.moves[i].mv;
                        self.moves[i].value = score_evasion(pos, m, self.main_history, &self.cont_hists);
                    }
                    self.cur = start;
                    self.stage = Stage::Evasion;
                }

                Stage::Evasion => {
                    if self.cur < self.moves.len() {
                        let ext = pick_best(&mut self.moves, self.cur);
                        self.cur += 1;
                        return Some(ext.mv);
                    }
                    return None;
                }

                // ============================================================
                // ProbCut
                // ============================================================
                Stage::ProbCutTT => {
                    self.stage = Stage::ProbCutInit;
                    return Some(self.tt_move);
                }

                Stage::ProbCutInit => {
                    let start = self.moves.len();
                    generate_moves(pos, GenType::Captures, &mut self.moves);
                    self.remove_tt_move(start);
                    for i in start..self.moves.len() {
                        let m = self.moves[i].mv;
                        self.moves[i].value = score_capture(pos, m, self.capture_history);
                    }
                    self.cur = start;
                    self.stage = Stage::ProbCut;
                }

                Stage::ProbCut => {
                    if self.cur < self.moves.len() {
                        let ext = pick_best(&mut self.moves, self.cur);
                        self.cur += 1;
                        if pos.see_ge(ext.mv, self.threshold) {
                            return Some(ext.mv);
                        }
                    } else {
                        return None;
                    }
                }

                // ============================================================
                // Quiescence search
                // ============================================================
                Stage::QSearchTT => {
                    self.stage = Stage::QCaptureInit;
                    return Some(self.tt_move);
                }

                Stage::QCaptureInit => {
                    let start = self.moves.len();
                    generate_moves(pos, GenType::Captures, &mut self.moves);
                    self.remove_tt_move(start);
                    for i in start..self.moves.len() {
                        let m = self.moves[i].mv;
                        self.moves[i].value = score_capture(pos, m, self.capture_history);
                    }
                    self.cur = start;
                    self.stage = Stage::QCapture;
                }

                Stage::QCapture => {
                    if self.cur < self.moves.len() {
                        let ext = pick_best(&mut self.moves, self.cur);
                        self.cur += 1;
                        return Some(ext.mv);
                    }
                    return None;
                }
            }
        }
    }

    /// Allow the search to tell the move picker to skip quiet moves.
    pub fn skip_quiets(&mut self) {
        self.skip_quiet_moves = true;
        if self.stage == Stage::Refutation
            || self.stage == Stage::QuietInit
            || self.stage == Stage::GoodQuiet
        {
            self.stage = Stage::BadCapture;
        }
    }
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

    fn empty_histories() -> (Box<ButterflyHistory>, CapturePieceToHistory) {
        (Box::new([[0i32; 65536]; 2]), [[[0i32; 8]; 64]; 16])
    }

    fn empty_pawn_history() -> Box<PawnHistoryTable> {
        unsafe {
            let layout = std::alloc::Layout::new::<PawnHistoryTable>();
            let ptr = std::alloc::alloc_zeroed(layout) as *mut PawnHistoryTable;
            Box::from_raw(ptr)
        }
    }

    fn empty_low_ply_history() -> Box<LowPlyHistory> {
        Box::new([[0i32; 65536]; 5])
    }

    #[test]
    fn test_movepicker_startpos_returns_moves() {
        let pos = init_and_pos("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
        let (mh, ch) = empty_histories();
        let ph = empty_pawn_history();
        let lph = empty_low_ply_history();
        let cont: [Option<&PieceToHistory>; 6] = [None; 6];

        let mut mp = MovePicker::new(&pos, Move::NONE, 4, 0, &mh, &ch, cont, &ph, &lph, [Move::NONE; 2], Move::NONE);

        let mut count = 0;
        while let Some(_m) = mp.next_move(&pos) {
            count += 1;
            if count > 300 {
                panic!("Too many moves, likely infinite loop");
            }
        }
        assert!(
            count >= 20,
            "Expected at least 20 moves from startpos, got {}",
            count
        );
    }

    #[test]
    fn test_movepicker_tt_move_first() {
        let pos = init_and_pos("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
        let (mh, ch) = empty_histories();
        let ph = empty_pawn_history();
        let lph = empty_low_ply_history();
        let cont: [Option<&PieceToHistory>; 6] = [None; 6];

        let tt_move = Move::new(Square::E2, Square::E4);
        let mut mp = MovePicker::new(&pos, tt_move, 4, 0, &mh, &ch, cont, &ph, &lph, [Move::NONE; 2], Move::NONE);

        let first = mp.next_move(&pos).unwrap();
        assert_eq!(first, tt_move, "TT move should be returned first");
    }

    #[test]
    fn test_movepicker_captures_position() {
        let pos =
            init_and_pos("rnbqkbnr/ppp1pppp/8/3p4/4P3/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 2");
        let (mh, ch) = empty_histories();
        let ph = empty_pawn_history();
        let lph = empty_low_ply_history();
        let cont: [Option<&PieceToHistory>; 6] = [None; 6];

        let mut mp = MovePicker::new(&pos, Move::NONE, 4, 0, &mh, &ch, cont, &ph, &lph, [Move::NONE; 2], Move::NONE);

        let mut moves = Vec::new();
        while let Some(m) = mp.next_move(&pos) {
            moves.push(m);
        }
        assert!(
            moves.len() > 20,
            "Expected > 20 moves with captures, got {}",
            moves.len()
        );
    }

    #[test]
    fn test_movepicker_quiescence() {
        let pos =
            init_and_pos("rnbqkbnr/ppp1pppp/8/3p4/4P3/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 2");
        let (mh, ch) = empty_histories();

        let mut mp = MovePicker::new_quiescence(&pos, Move::NONE, &mh, &ch);

        let mut count = 0;
        while let Some(_m) = mp.next_move(&pos) {
            count += 1;
        }
        assert!(
            count >= 1,
            "Expected at least 1 capture in quiescence, got {}",
            count
        );
    }

    #[test]
    fn test_movepicker_evasion() {
        let mut pos = init_and_pos("4k3/8/8/8/8/8/8/4K3 w - - 0 1");
        pos.put_piece(Piece::BlackRook, Square::E2);
        let king_sq = pos.king_square(Color::White);
        let checkers =
            pos.attackers_to(king_sq, pos.occupied()) & pos.pieces_by_color(Color::Black);
        pos.state_mut().checkers_bb = checkers;

        let (mh, ch) = empty_histories();
        let cont: [Option<&PieceToHistory>; 6] = [None; 6];

        let mut mp = MovePicker::new_evasion(&pos, Move::NONE, &mh, &ch, cont);

        let mut count = 0;
        while let Some(_m) = mp.next_move(&pos) {
            count += 1;
            if count > 300 {
                panic!("Too many moves");
            }
        }
        assert!(count > 0, "Expected evasion moves, got 0");
    }

    #[test]
    fn test_movepicker_probcut() {
        let pos =
            init_and_pos("rnbqkbnr/ppp1pppp/8/3p4/4P3/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 2");
        let (_, ch) = empty_histories();

        let mut mp = MovePicker::new_probcut(&pos, Move::NONE, 0, &ch);

        let mut count = 0;
        while let Some(_m) = mp.next_move(&pos) {
            count += 1;
        }
        assert!(
            count >= 1,
            "Expected at least 1 ProbCut capture, got {}",
            count
        );
    }

    #[test]
    fn test_skip_quiets() {
        let pos = init_and_pos("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
        let (mh, ch) = empty_histories();
        let ph = empty_pawn_history();
        let lph = empty_low_ply_history();
        let cont: [Option<&PieceToHistory>; 6] = [None; 6];

        let mut mp = MovePicker::new(&pos, Move::NONE, 4, 0, &mh, &ch, cont, &ph, &lph, [Move::NONE; 2], Move::NONE);

        mp.skip_quiets();

        let mut count = 0;
        while let Some(_m) = mp.next_move(&pos) {
            count += 1;
        }
        assert_eq!(count, 0, "Expected 0 moves with skipped quiets, got {}", count);
    }

    #[test]
    fn test_partial_insertion_sort() {
        let mut moves = vec![
            ExtMove { mv: Move::NONE, value: 100 },
            ExtMove { mv: Move::NONE, value: 500 },
            ExtMove { mv: Move::NONE, value: -200 },
            ExtMove { mv: Move::NONE, value: 300 },
            ExtMove { mv: Move::NONE, value: -5000 },
            ExtMove { mv: Move::NONE, value: 50 },
        ];

        partial_insertion_sort(&mut moves, 0);

        assert_eq!(moves[0].value, 500);
        assert_eq!(moves[1].value, 300);
        assert_eq!(moves[2].value, 100);
        assert_eq!(moves[3].value, 50);
    }

    #[test]
    fn test_tt_move_not_duplicated() {
        let pos =
            init_and_pos("rnbqkbnr/ppp1pppp/8/3p4/4P3/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 2");
        let (mh, ch) = empty_histories();
        let ph = empty_pawn_history();
        let lph = empty_low_ply_history();
        let cont: [Option<&PieceToHistory>; 6] = [None; 6];

        let tt_move = Move::new(Square::E4, Square::D5);
        let mut mp = MovePicker::new(&pos, tt_move, 4, 0, &mh, &ch, cont, &ph, &lph, [Move::NONE; 2], Move::NONE);

        let mut moves = Vec::new();
        while let Some(m) = mp.next_move(&pos) {
            moves.push(m);
        }

        let tt_count = moves.iter().filter(|&&m| m == tt_move).count();
        assert_eq!(tt_count, 1, "TT move should appear exactly once, got {}", tt_count);
    }

    #[test]
    fn test_captures_before_quiets() {
        let pos =
            init_and_pos("rnbqkbnr/ppp1pppp/8/3p4/4P3/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 2");
        let (mh, ch) = empty_histories();
        let ph = empty_pawn_history();
        let lph = empty_low_ply_history();
        let cont: [Option<&PieceToHistory>; 6] = [None; 6];

        let mut mp = MovePicker::new(&pos, Move::NONE, 4, 0, &mh, &ch, cont, &ph, &lph, [Move::NONE; 2], Move::NONE);

        let first = mp.next_move(&pos).unwrap();
        let to = first.to_sq();

        let captured = pos.piece_on(to);
        let is_capture = captured != Piece::NoPiece || first.move_type() == MoveType::EnPassant;
        assert!(is_capture, "First move should be a capture");
    }
}
