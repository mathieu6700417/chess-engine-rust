// Search algorithm
// See docs/03_recherche.md

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use crate::evaluate;
use crate::history;
use crate::history::{
    ButterflyHistory, CapturePieceToHistory, ContinuationCorrectionTable, CorrectionHistory,
    LowPlyHistory, PawnHistoryTable, PieceToHistory,
};
use crate::movepicker::MovePicker;
use crate::position::Position;
use crate::timeman::{self, TimeManager};
use crate::tt::TranspositionTable;
use crate::types::*;
use crate::uci::move_to_uci;

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

const MAX_SEARCH_PLY: i32 = MAX_PLY;
const LMR_TABLE_SIZE: usize = 256;
const NODE_CHECK_INTERVAL: u64 = 2048;
const PV_MAX_LEN: usize = MAX_PLY as usize + 1;

/// Stack-allocated PV line — avoids heap allocation in the search hot path.
#[derive(Clone)]
struct Pv {
    moves: [Move; PV_MAX_LEN],
    len: usize,
}

impl Pv {
    fn new() -> Self {
        Pv {
            moves: [Move::NONE; PV_MAX_LEN],
            len: 0,
        }
    }

    fn clear(&mut self) {
        self.len = 0;
    }

    fn update(&mut self, m: Move, child: &Pv) {
        self.moves[0] = m;
        let copy_len = child.len.min(PV_MAX_LEN - 1);
        self.moves[1..1 + copy_len].copy_from_slice(&child.moves[..copy_len]);
        self.len = 1 + copy_len;
    }

    fn to_vec(&self) -> Vec<Move> {
        self.moves[..self.len].to_vec()
    }
}

// Stack offset: we add SS_OFFSET to ply so that lookback (ply - 7) is always >= 0
const SS_OFFSET: usize = 7;
const STACK_SIZE: usize = MAX_PLY as usize + SS_OFFSET + 4;

// ---------------------------------------------------------------------------
// LMR reduction table (precomputed)
// ---------------------------------------------------------------------------

// Stockfish Classical 2D LMR table: Reductions[d][m] = 0.83 + ln(d) * ln(m) / 2.36
// Stored in 1/1024 units for integer arithmetic (matching the adjustment convention).
static mut LMR_REDUCTIONS: [[i32; LMR_TABLE_SIZE]; LMR_TABLE_SIZE] = [[0; LMR_TABLE_SIZE]; LMR_TABLE_SIZE];

#[allow(clippy::needless_range_loop)]
pub fn init_reductions() {
    unsafe {
        for d in 1..LMR_TABLE_SIZE {
            for m in 1..LMR_TABLE_SIZE {
                LMR_REDUCTIONS[d][m] =
                    ((0.83 + (d as f64).ln() * (m as f64).ln() / 2.36) * 1024.0) as i32;
            }
        }
    }
}

fn reduction(depth: i32, move_count: i32) -> i32 {
    let d = (depth as usize).clamp(1, LMR_TABLE_SIZE - 1);
    let m = (move_count as usize).clamp(1, LMR_TABLE_SIZE - 1);
    unsafe { LMR_REDUCTIONS[d][m] }
}

// ---------------------------------------------------------------------------
// Per-ply search stack entry
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct StackEntry {
    eval: Value,
    current_move: Move,
    moved_piece: Piece,
    to_sq: Square,
    cutoff_cnt: i32,
    killers: [Move; 2],
}

impl StackEntry {
    /// Returns (piece_index, to_index) if this entry has a valid move, else None.
    #[inline]
    fn move_context(&self) -> Option<(usize, usize)> {
        if self.moved_piece != Piece::NoPiece && (self.to_sq as u8) < 64 {
            Some((self.moved_piece as usize, self.to_sq as u8 as usize))
        } else {
            None
        }
    }
}

impl Default for StackEntry {
    fn default() -> Self {
        StackEntry {
            eval: VALUE_NONE,
            current_move: Move::NONE,
            moved_piece: Piece::NoPiece,
            to_sq: Square::None,
            cutoff_cnt: 0,
            killers: [Move::NONE; 2],
        }
    }
}

// ---------------------------------------------------------------------------
// Search tables (heap-allocated history tables)
// ---------------------------------------------------------------------------

/// Counter move table: indexed by [piece][to_sq] -> Move
/// Stores the move that refuted the opponent's previous move.
pub type CounterMoveTable = [[Move; 64]; 16];

pub struct SearchTables {
    pub main_history: Box<ButterflyHistory>,
    pub capture_history: Box<CapturePieceToHistory>,
    /// Continuation history: indexed by [prev_piece][prev_to_sq] -> PieceToHistory
    /// Each PieceToHistory is indexed by [piece][to_sq]
    pub cont_history: Box<[[PieceToHistory; 64]; 16]>,
    pub pawn_history: Box<PawnHistoryTable>,
    pub low_ply_history: Box<LowPlyHistory>,
    /// Counter move table: [prev_piece][prev_to] -> refutation move
    pub counter_moves: Box<CounterMoveTable>,
    // Correction histories
    pub corr_pawn: Box<CorrectionHistory>,
    pub corr_minor: Box<CorrectionHistory>,
    pub corr_non_pawn_white: Box<CorrectionHistory>,
    pub corr_non_pawn_black: Box<CorrectionHistory>,
    pub cont_corr: Box<ContinuationCorrectionTable>,
}

/// Allocate a Box<T> and fill every i32 slot with `val`.
unsafe fn alloc_filled_box<T>(val: i32) -> Box<T> {
    let layout = std::alloc::Layout::new::<T>();
    let ptr = if val == 0 {
        std::alloc::alloc_zeroed(layout)
    } else {
        std::alloc::alloc(layout)
    };
    if ptr.is_null() {
        std::alloc::handle_alloc_error(layout);
    }
    if val != 0 {
        let count = layout.size() / 4;
        let slice = std::slice::from_raw_parts_mut(ptr as *mut i32, count);
        slice.fill(val);
    }
    Box::from_raw(ptr as *mut T)
}

impl Default for SearchTables {
    fn default() -> Self {
        Self::new()
    }
}

impl SearchTables {
    pub fn new() -> Self {
        unsafe {
            SearchTables {
                main_history: Box::new([[0i32; 65536]; 2]),
                capture_history: alloc_filled_box::<CapturePieceToHistory>(history::CAPTURE_HISTORY_INIT),
                cont_history: alloc_filled_box::<[[PieceToHistory; 64]; 16]>(history::CONTINUATION_HISTORY_INIT),
                pawn_history: alloc_filled_box::<PawnHistoryTable>(history::PAWN_HISTORY_INIT),
                low_ply_history: alloc_filled_box::<LowPlyHistory>(history::LOW_PLY_HISTORY_INIT),
                counter_moves: alloc_filled_box::<CounterMoveTable>(0), // 0 = Move::NONE
                corr_pawn: alloc_filled_box::<CorrectionHistory>(0),
                corr_minor: alloc_filled_box::<CorrectionHistory>(0),
                corr_non_pawn_white: alloc_filled_box::<CorrectionHistory>(0),
                corr_non_pawn_black: alloc_filled_box::<CorrectionHistory>(0),
                cont_corr: alloc_filled_box::<ContinuationCorrectionTable>(history::CONTINUATION_CORRECTION_INIT),
            }
        }
    }

    pub fn age(&mut self) {
        for c in 0..2 {
            for entry in self.main_history[c].iter_mut() {
                *entry = *entry * history::MAIN_HISTORY_AGING_FACTOR / 1024;
            }
        }
    }
}

/// Build continuation history references for MovePicker from the search stack
fn get_cont_hists<'a>(
    stack: &[StackEntry],
    ss: usize,
    cont_history: &'a [[PieceToHistory; 64]; 16],
) -> [Option<&'a PieceToHistory>; 6] {
    let mut result: [Option<&'a PieceToHistory>; 6] = [None; 6];
    for (i, lb) in [1, 2, 3, 4, 5, 6].iter().enumerate() {
        if ss >= *lb {
            if let Some((piece, to)) = stack[ss - lb].move_context() {
                result[i] = Some(&cont_history[piece][to]);
            }
        }
    }
    result
}

/// Compute composite stat_score for a quiet move using main + continuation + pawn histories
#[inline]
fn stat_score(
    tables: &SearchTables,
    stack: &[StackEntry],
    ss: usize,
    pos: &Position,
    us: Color,
    m: Move,
    piece: Piece,
) -> i32 {
    let move_idx = m.raw() as usize;
    let to = m.to_sq() as u8 as usize;
    let mut score = 2 * tables.main_history[us as usize][move_idx];

    for &ci in &history::CONT_HIST_INDICES {
        let lb = ci + 1;
        if ss >= lb {
            if let Some((prev_piece, prev_to)) = stack[ss - lb].move_context() {
                score += tables.cont_history[prev_piece][prev_to][piece as usize][to];
            }
        }
    }

    let pawn_key_idx = (pos.state().pawn_key as usize) % history::PAWN_HISTORY_SIZE;
    score += 2 * tables.pawn_history[pawn_key_idx][piece as usize][to];

    score
}

// ---------------------------------------------------------------------------
// SearchInfo — search state
// ---------------------------------------------------------------------------

/// Result returned by each search thread for voting.
pub struct ThreadResult {
    pub best_move: Move,
    pub score: Value,
    pub completed_depth: i32,
    pub pv: Vec<Move>,
}

pub struct SearchInfo {
    pub nodes: u64,
    pub start_time: Instant,
    pub time_limit_ms: u64,
    pub depth_limit: i32,
    pub stop: Arc<AtomicBool>,
    pub sel_depth: i32,
    // Null move pruning minimum ply
    nmp_min_ply: i32,
    // Optimism values per color
    optimism: [Value; 2],
    // Root aspiration window delta
    root_delta: Value,
    // Time management
    pub tm: TimeManager,
    pub use_tm: bool,
    // Best move tracking for time management
    tm_best_move: Move,
    tm_last_best_move_depth: i32,
    tm_total_best_move_changes: f64,
    tm_iter_best_move_changes: f64,
    tm_nodes_best_move: u64,
}

impl Default for SearchInfo {
    fn default() -> Self {
        Self::new()
    }
}

impl SearchInfo {
    pub fn new() -> Self {
        Self::with_stop(Arc::new(AtomicBool::new(false)))
    }

    pub fn with_stop(stop: Arc<AtomicBool>) -> Self {
        SearchInfo {
            nodes: 0,
            start_time: Instant::now(),
            time_limit_ms: u64::MAX,
            depth_limit: MAX_SEARCH_PLY,
            stop,
            sel_depth: 0,
            nmp_min_ply: 0,
            optimism: [0; 2],
            root_delta: VALUE_INFINITE,
            tm: TimeManager::new(),
            use_tm: false,
            tm_best_move: Move::NONE,
            tm_last_best_move_depth: 0,
            tm_total_best_move_changes: 0.0,
            tm_iter_best_move_changes: 0.0,
            tm_nodes_best_move: 0,
        }
    }

    pub fn init_time_manager(&mut self, time_left_ms: i64, increment_ms: i64,
                              moves_to_go: Option<i32>, ply: i32, ponder: bool) {
        self.tm.init(time_left_ms, increment_ms, moves_to_go, 10, ply, ponder);
        self.use_tm = true;
    }

    #[inline]
    fn should_stop(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    #[inline]
    fn set_stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    fn check_time(&self) -> bool {
        let elapsed = self.start_time.elapsed().as_millis() as u64;
        if self.use_tm {
            elapsed as i64 >= self.tm.maximum_time
        } else {
            elapsed >= self.time_limit_ms
        }
    }

    fn elapsed_ms(&self) -> u64 {
        self.start_time.elapsed().as_millis() as u64
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

#[inline]
fn mate_in(ply: i32) -> Value {
    VALUE_MATE - ply
}

#[inline]
fn mated_in(ply: i32) -> Value {
    -VALUE_MATE + ply
}

#[inline]
fn is_mate_score(v: Value) -> bool {
    v.abs() >= VALUE_MATE_IN_MAX_PLY
}

#[inline]
fn value_to_tt(v: Value, ply: i32) -> Value {
    if v >= VALUE_MATE_IN_MAX_PLY {
        v + ply
    } else if v <= VALUE_MATED_IN_MAX_PLY {
        v - ply
    } else {
        v
    }
}

#[inline]
fn value_from_tt(v: Value, ply: i32) -> Value {
    if v >= VALUE_MATE_IN_MAX_PLY {
        v - ply
    } else if v <= VALUE_MATED_IN_MAX_PLY {
        v + ply
    } else {
        v
    }
}

fn is_capture(pos: &Position, m: Move) -> bool {
    let to = m.to_sq();
    pos.piece_on(to) != Piece::NoPiece || m.move_type() == MoveType::EnPassant
}

#[inline]
fn is_decisive(v: Value) -> bool {
    v.abs() >= VALUE_TB_WIN_IN_MAX_PLY
}

fn captured_piece_type(pos: &Position, m: Move) -> PieceType {
    if m.move_type() == MoveType::EnPassant {
        PieceType::Pawn
    } else {
        pos.piece_on(m.to_sq()).piece_type()
    }
}

// ---------------------------------------------------------------------------
// History update helpers
// ---------------------------------------------------------------------------

fn update_main_history(tables: &mut SearchTables, us: Color, m: Move, bonus: i32) {
    let idx = m.raw() as usize;
    let old = tables.main_history[us as usize][idx];
    tables.main_history[us as usize][idx] =
        history::stats_update(old, bonus, history::BUTTERFLY_HISTORY_LIMIT);
}

fn update_capture_history(tables: &mut SearchTables, piece: Piece, to: Square, captured_pt: PieceType, bonus: i32) {
    let to_idx = to as u8 as usize;
    let old = tables.capture_history[piece as usize][to_idx][captured_pt as usize];
    tables.capture_history[piece as usize][to_idx][captured_pt as usize] =
        history::stats_update(old, bonus, history::CAPTURE_HISTORY_LIMIT);
}

fn update_cont_histories(
    tables: &mut SearchTables,
    stack: &[StackEntry],
    ss: usize,
    piece: Piece,
    to: Square,
    bonus: i32,
) {
    let to_idx = to as u8 as usize;
    if to_idx >= 64 { return; }
    for &ci in &history::CONT_HIST_INDICES {
        let lb = ci + 1;
        if ss >= lb {
            if let Some((prev_piece, prev_to)) = stack[ss - lb].move_context() {
                let ch = &mut tables.cont_history[prev_piece][prev_to];
                let old = ch[piece as usize][to_idx];
                ch[piece as usize][to_idx] =
                    history::stats_update(old, bonus, history::PIECE_TO_HISTORY_LIMIT);
            }
        }
    }
}

/// Look up a continuation correction entry, returning the init value if invalid.
#[inline]
fn cont_corr_lookup(
    tables: &SearchTables,
    stack: &[StackEntry],
    ss: usize,
    us: usize,
    lookback: usize,
    p_piece: usize,
    p_to: usize,
) -> i64 {
    if ss >= lookback {
        if let Some((prev_piece, prev_to)) = stack[ss - lookback].move_context() {
            return tables.cont_corr[us][prev_piece][prev_to][p_piece][p_to] as i64;
        }
    }
    history::CONTINUATION_CORRECTION_INIT as i64
}

/// Compute correction value to adjust static eval
#[inline]
fn compute_correction_value(
    tables: &SearchTables,
    stack: &[StackEntry],
    ss: usize,
    pos: &Position,
    us: Color,
) -> i64 {
    let state = pos.state();
    let us_idx = us as usize;

    // Key-indexed corrections
    let keys_and_weights: [(u64, &CorrectionHistory, i64); 4] = [
        (state.pawn_key, &*tables.corr_pawn, 11433),
        (state.minor_piece_key, &*tables.corr_minor, 8823),
        (state.non_pawn_key[0], &*tables.corr_non_pawn_white, 12749),
        (state.non_pawn_key[1], &*tables.corr_non_pawn_black, 12749),
    ];

    let mut cv = 0i64;
    for &(key, table, weight) in &keys_and_weights {
        let idx = (key as usize) % history::CORRECTION_HISTORY_SIZE;
        cv += weight * table[us_idx][idx] as i64;
    }

    // Continuation corrections: use parent move (ss-1) indexed by ss-2 and ss-4
    let cntcv = if let Some((p_piece, p_to)) = ss.checked_sub(1).and_then(|i| stack[i].move_context()) {
        cont_corr_lookup(tables, stack, ss, us_idx, 2, p_piece, p_to)
            + cont_corr_lookup(tables, stack, ss, us_idx, 4, p_piece, p_to)
    } else {
        2 * history::CONTINUATION_CORRECTION_INIT as i64
    };

    cv + 8022 * cntcv
}

/// Update correction histories when search score differs from static eval
fn update_correction_histories(
    tables: &mut SearchTables,
    stack: &[StackEntry],
    ss: usize,
    pos: &Position,
    us: Color,
    bonus: i32,
) {
    let state = pos.state();
    let us_idx = us as usize;
    let limit = history::CORRECTION_HISTORY_LIMIT;

    // Key-indexed corrections: (key, table, bonus_scale)
    let updates: [(u64, &mut CorrectionHistory, i32); 4] = [
        (state.pawn_key, &mut *tables.corr_pawn, 128),
        (state.minor_piece_key, &mut *tables.corr_minor, 155),
        (state.non_pawn_key[0], &mut *tables.corr_non_pawn_white, 181),
        (state.non_pawn_key[1], &mut *tables.corr_non_pawn_black, 181),
    ];
    for (key, table, scale) in updates {
        let idx = (key as usize) % history::CORRECTION_HISTORY_SIZE;
        let old = table[us_idx][idx];
        table[us_idx][idx] = history::stats_update(old, bonus * scale / 128, limit);
    }

    // Continuation corrections: parent move (ss-1) indexed by ss-2 and ss-4
    if let Some((p_piece, p_to)) = ss.checked_sub(1).and_then(|i| stack[i].move_context()) {
        for &(lookback, scale) in &[(2usize, 129i32), (4, 61)] {
            if ss >= lookback {
                if let Some((prev_piece, prev_to)) = stack[ss - lookback].move_context() {
                    let entry = &mut tables.cont_corr[us_idx][prev_piece][prev_to][p_piece][p_to];
                    *entry = history::stats_update(*entry, bonus * scale / 128, limit);
                }
            }
        }
    }
}

fn update_pawn_history(tables: &mut SearchTables, pos: &Position, piece: Piece, to: Square, bonus: i32) {
    let pawn_key_idx = (pos.state().pawn_key as usize) % history::PAWN_HISTORY_SIZE;
    let to_idx = to as u8 as usize;
    if to_idx >= 64 { return; }
    let scaled = if bonus > 0 { bonus * 967 / 1024 } else { bonus * 535 / 1024 };
    let old = tables.pawn_history[pawn_key_idx][piece as usize][to_idx];
    tables.pawn_history[pawn_key_idx][piece as usize][to_idx] =
        history::stats_update(old, scaled, history::PAWN_HISTORY_LIMIT);
}

fn update_low_ply_history(tables: &mut SearchTables, ply: i32, m: Move, bonus: i32) {
    if ply < 5 {
        let idx = m.raw() as usize;
        let scaled = bonus * 714 / 1024;
        let old = tables.low_ply_history[ply as usize][idx];
        tables.low_ply_history[ply as usize][idx] =
            history::stats_update(old, scaled, history::LOW_PLY_HISTORY_LIMIT);
    }
}

/// Update all history tables on beta cutoff
#[allow(clippy::too_many_arguments)]
fn update_all_stats(
    tables: &mut SearchTables,
    stack: &[StackEntry],
    ss: usize,
    pos: &Position,
    us: Color,
    best_move: Move,
    depth: i32,
    ply: i32,
    is_best_capture: bool,
    quiets_searched: &[(Move, Piece)],
    captures_searched: &[(Move, Piece, PieceType)],
) {
    let bonus = history::update_bonus(depth, false, 0);
    let malus = history::update_malus(depth);

    if is_best_capture {
        // Capture cutoff: update capture history
        let piece = pos.piece_on(best_move.from_sq());
        let cpt = captured_piece_type(pos, best_move);
        update_capture_history(tables, piece, best_move.to_sq(), cpt, bonus);
        // Malus for other captures
        for &(cm, cp, cpt2) in captures_searched {
            if cm != best_move {
                update_capture_history(tables, cp, cm.to_sq(), cpt2, -malus);
            }
        }
    } else {
        // Quiet cutoff: update main + continuation + pawn + lowply histories
        let piece = pos.piece_on(best_move.from_sq());
        let scaled_bonus = bonus * 810 / 1024;
        update_main_history(tables, us, best_move, scaled_bonus);
        update_cont_histories(tables, stack, ss, piece, best_move.to_sq(), scaled_bonus * 898 / 1024);
        update_pawn_history(tables, pos, piece, best_move.to_sq(), scaled_bonus);
        update_low_ply_history(tables, ply, best_move, scaled_bonus);

        // Malus for other quiets (with progressive degradation)
        let mut actual_malus = malus * 1159 / 1024;
        for &(qm, qp) in quiets_searched {
            if qm != best_move {
                update_main_history(tables, us, qm, -actual_malus);
                update_cont_histories(tables, stack, ss, qp, qm.to_sq(), -actual_malus * 898 / 1024);
                update_pawn_history(tables, pos, qp, qm.to_sq(), -actual_malus);
                update_low_ply_history(tables, ply, qm, -actual_malus);
                actual_malus = actual_malus * 963 / 1024;
            }
        }

        // Malus for captures (they didn't cause cutoff, quiet did)
        for &(cm, cp, cpt) in captures_searched {
            update_capture_history(tables, cp, cm.to_sq(), cpt, -malus * 1561 / 1024);
        }
    }
}

// ---------------------------------------------------------------------------
// Iterative deepening
// ---------------------------------------------------------------------------

pub fn iterative_deepening(
    pos: &mut Position,
    info: &mut SearchInfo,
    tt: &TranspositionTable,
    thread_idx: usize,
) -> ThreadResult {
    init_reductions();

    let is_main = thread_idx == 0;

    let mut tables = SearchTables::new();
    let mut stack = [StackEntry::default(); STACK_SIZE];

    let mut best_move = Move::NONE;
    let mut best_score: Value = -VALUE_INFINITE;
    let mut completed_depth: i32 = 0;
    let mut pv = Pv::new();
    let mut mean_score: Value = VALUE_ZERO;
    let mut failed_high_cnt: i32;
    let mut prev_iter_score: Value = VALUE_ZERO;
    let _ = prev_iter_score; // overwritten each iteration

    // Iterative deepening loop
    for depth in 1..=info.depth_limit.min(MAX_SEARCH_PLY) {
        if info.should_stop() {
            break;
        }

        info.sel_depth = 0;
        // Reset stack entries for this iteration
        for entry in stack.iter_mut() {
            entry.eval = VALUE_NONE;
            entry.cutoff_cnt = 0;
        }

        let mut score: Value = best_score;
        let mut cur_pv = Pv::new();

        if depth < 2 {
            // Full window for depth 1
            info.root_delta = VALUE_INFINITE;
            score = search(
                pos, info, tt, &mut tables, &mut stack,
                -VALUE_INFINITE, VALUE_INFINITE,
                depth, 0,
                true, false,
                &mut cur_pv,
                Move::NONE,
            );
        } else {
            // Aspiration window with thread-based diversification
            let mut delta = 9 + (thread_idx % 8) as i32 + (mean_score.abs() / 14847);
            let mut alpha = (mean_score - delta).max(-VALUE_INFINITE);
            let mut beta = (mean_score + delta).min(VALUE_INFINITE);
            failed_high_cnt = 0;

            let us = pos.side_to_move;
            let opt = 142 * mean_score / (mean_score.abs() + 86);
            info.optimism[us as usize] = opt;
            info.optimism[us.opposite() as usize] = -opt;
            info.root_delta = beta - alpha;

            loop {
                if info.should_stop() {
                    break;
                }

                let search_depth = (depth - failed_high_cnt / 6).max(1);

                cur_pv.clear();
                info.root_delta = beta - alpha;
                score = search(
                    pos, info, tt, &mut tables, &mut stack,
                    alpha, beta,
                    search_depth, 0,
                    true, false,
                    &mut cur_pv,
                    Move::NONE,
                );

                if info.should_stop() {
                    break;
                }

                if score <= alpha {
                    beta = (alpha + beta) / 2;
                    alpha = (score - delta).max(-VALUE_INFINITE);
                    failed_high_cnt = 0;
                    delta += delta / 3;
                } else if score >= beta {
                    beta = (score + delta).min(VALUE_INFINITE);
                    failed_high_cnt += 1;
                    delta += delta / 3;
                } else {
                    break;
                }
            }
        }

        if info.should_stop() && best_move != Move::NONE {
            break;
        }

        best_score = score;
        completed_depth = depth;

        // Track best move changes for time management
        if cur_pv.len > 0 {
            let new_best = cur_pv.moves[0];
            if is_main {
                if new_best != info.tm_best_move {
                    info.tm_iter_best_move_changes += 1.0;
                    info.tm_last_best_move_depth = depth;
                    info.tm_best_move = new_best;
                    info.tm_nodes_best_move = 0;
                }
                info.tm_nodes_best_move = info.nodes;
            }
            best_move = new_best;
            pv = cur_pv;
        }

        if is_main {
            // Decay + accumulate best move changes (Stockfish-style)
            info.tm_total_best_move_changes = info.tm_total_best_move_changes / 2.0
                + info.tm_iter_best_move_changes;
            info.tm_iter_best_move_changes = 0.0;
        }

        prev_iter_score = if depth == 1 { best_score } else { mean_score };

        if depth == 1 {
            mean_score = best_score;
        } else {
            mean_score = (mean_score + best_score) / 2;
        }

        // Age history between iterations
        tables.age();

        // Only main thread prints UCI info and manages time
        if is_main {
            let elapsed = info.elapsed_ms().max(1);
            let nps = info.nodes * 1000 / elapsed;
            let score_str = if best_score.abs() >= VALUE_MATE_IN_MAX_PLY {
                let mate_dist = if best_score > 0 {
                    (VALUE_MATE - best_score + 1) / 2
                } else {
                    -(VALUE_MATE + best_score) / 2
                };
                format!("mate {}", mate_dist)
            } else {
                format!("cp {}", best_score)
            };

            let pv_str: String = pv.moves[..pv.len].iter()
                .map(|m| move_to_uci(*m))
                .collect::<Vec<_>>()
                .join(" ");

            println!(
                "info depth {} seldepth {} score {} nodes {} nps {} time {} pv {}",
                depth, info.sel_depth, score_str, info.nodes, nps, elapsed, pv_str,
            );
            let _ = std::io::Write::flush(&mut std::io::stdout());

            // Time management: decide whether to stop or continue
            if info.use_tm {
                let elapsed_i64 = elapsed as i64;

                let prev_avg = if info.tm.best_previous_average_score != VALUE_INFINITE {
                    info.tm.best_previous_average_score
                } else {
                    mean_score
                };
                let fe = timeman::falling_eval(prev_avg, best_score, prev_iter_score);
                let tr = timeman::time_reduction_sigmoid(depth, info.tm_last_best_move_depth);
                let inst = timeman::instability(info.tm_total_best_move_changes, 1.0);
                let eff = timeman::effort(info.tm_nodes_best_move, info.nodes);

                if info.tm.elapsed_should_stop(elapsed_i64, fe, tr, inst, eff) {
                    info.set_stop();
                    break;
                }

                if !info.tm.can_start_new_iteration(elapsed_i64, fe, tr, inst, eff) {
                    info.set_stop();
                    break;
                }
            } else if info.check_time() {
                info.set_stop();
                break;
            }
        }
    }

    // Update TimeManager state for next search (persists across moves)
    if is_main && info.use_tm {
        info.tm.best_previous_score = best_score;
        if info.tm.best_previous_average_score != VALUE_INFINITE {
            info.tm.best_previous_average_score =
                (info.tm.best_previous_average_score + best_score) / 2;
        } else {
            info.tm.best_previous_average_score = best_score;
        }
    }

    ThreadResult {
        best_move,
        score: best_score,
        completed_depth,
        pv: pv.to_vec(),
    }
}

// ---------------------------------------------------------------------------
// Alpha-Beta PVS search
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn search(
    pos: &mut Position,
    info: &mut SearchInfo,
    tt: &TranspositionTable,
    tables: &mut SearchTables,
    stack: &mut [StackEntry],
    mut alpha: Value,
    beta: Value,
    mut depth: i32,
    ply: i32,
    pv_node: bool,
    cut_node: bool,
    pv: &mut Pv,
    excluded_move: Move,
) -> Value {
    if depth <= 0 {
        return quiescence(pos, info, tt, tables, stack, alpha, beta, ply, 0);
    }

    info.nodes += 1;
    if info.nodes % NODE_CHECK_INTERVAL == 0 && info.check_time() {
        info.set_stop();
    }
    if info.should_stop() {
        return VALUE_ZERO;
    }

    let ss = ply as usize + SS_OFFSET;

    if ply > info.sel_depth {
        info.sel_depth = ply;
    }

    if ply >= MAX_SEARCH_PLY {
        return evaluate::evaluate(pos);
    }

    let root_node = ply == 0;
    let in_check = pos.in_check();

    // -----------------------------------------------------------------------
    // Draw detection: repetition and 50-move rule
    // -----------------------------------------------------------------------
    if !root_node {
        let state = pos.state();
        // 50-move rule: draw if rule50 >= 100 and not mated
        if state.rule50 >= 100 && !in_check {
            return VALUE_DRAW;
            // In check with rule50 >= 100: draw only if there's a legal move
            // (if no legal move, it's checkmate which overrides 50-move rule)
        }
        // Repetition detection
        // repetition >= 1 means we've seen this position before in the game tree
        if state.repetition >= 1 {
            return VALUE_DRAW;
        }
    }
    let us = pos.side_to_move;
    let all_node = !pv_node && !cut_node;

    if in_check {
        depth += 1;
    }

    // -----------------------------------------------------------------------
    // Mate distance pruning
    // -----------------------------------------------------------------------
    if !root_node {
        alpha = alpha.max(mated_in(ply));
        let local_beta = beta.min(mate_in(ply + 1));
        if alpha >= local_beta {
            return alpha;
        }
    }

    // -----------------------------------------------------------------------
    // TT probe
    // -----------------------------------------------------------------------
    let key = pos.state().key;
    let (tt_hit, tt_entry_opt) = if excluded_move == Move::NONE {
        tt.probe(key)
    } else {
        (false, None)
    };
    let tt_move = if let Some(ref e) = tt_entry_opt { e.mv() } else { Move::NONE };
    let tt_value = if let Some(ref e) = tt_entry_opt {
        value_from_tt(e.value(), ply)
    } else {
        VALUE_NONE
    };
    let tt_depth = if let Some(ref e) = tt_entry_opt { e.depth() } else { -1 };
    let tt_bound = if let Some(ref e) = tt_entry_opt { e.bound() } else { Bound::None };
    let tt_pv = pv_node || (tt_hit && tt_entry_opt.as_ref().is_some_and(|e| e.is_pv()));
    let tt_capture = tt_move != Move::NONE && is_capture(pos, tt_move);

    // TT cutoff (non-PV nodes only)
    if !pv_node
        && tt_hit
        && tt_depth >= depth
        && tt_value != VALUE_NONE
    {
        match tt_bound {
            Bound::Exact => return tt_value,
            Bound::Lower if tt_value >= beta => return tt_value,
            Bound::Upper if tt_value <= alpha => return tt_value,
            _ => {}
        }
    }

    // -----------------------------------------------------------------------
    // Static eval
    // -----------------------------------------------------------------------
    let raw_eval = if in_check {
        -VALUE_INFINITE
    } else if tt_hit {
        let e = tt_entry_opt.as_ref().unwrap();
        let ev = if e.eval() != VALUE_NONE { e.eval() } else { evaluate::evaluate(pos) };
        if tt_value != VALUE_NONE {
            match tt_bound {
                Bound::Lower if tt_value > ev => tt_value,
                Bound::Upper if tt_value < ev => tt_value,
                Bound::Exact => tt_value,
                _ => ev,
            }
        } else {
            ev
        }
    } else {
        evaluate::evaluate(pos)
    };

    let eval = if in_check {
        raw_eval
    } else {
        let cv = compute_correction_value(tables, stack, ss, pos, us);
        (raw_eval + (cv / 131072) as i32)
            .clamp(VALUE_TB_LOSS_IN_MAX_PLY + 1, VALUE_TB_WIN_IN_MAX_PLY - 1)
    };

    stack[ss].eval = eval;

    let improving = !in_check && ply >= 2 && ss >= 2 && {
        let prev2 = stack[ss - 2].eval;
        prev2 != VALUE_NONE && prev2 != -VALUE_INFINITE && eval > prev2
    };

    let opponent_worsening = !in_check && ply >= 1 && ss >= 1 && {
        let prev1 = stack[ss - 1].eval;
        prev1 != VALUE_NONE && prev1 != -VALUE_INFINITE && eval > -prev1
    };

    stack[ss].cutoff_cnt = 0;

    // -----------------------------------------------------------------------
    // Razoring
    // -----------------------------------------------------------------------
    if !pv_node
        && !in_check
        && depth <= 3
        && eval < alpha - 507 - 312 * depth * depth
    {
        return quiescence(pos, info, tt, tables, stack, alpha, beta, ply, 0);
    }

    // -----------------------------------------------------------------------
    // Static futility / reverse futility pruning
    // -----------------------------------------------------------------------
    if !pv_node
        && !in_check
        && !tt_pv
        && depth < 16
        && eval >= beta
    {
        let no_tt_hit = !tt_hit;
        let mult = 77 - 22 * no_tt_hit as i32;
        let futility_margin = mult * depth
            - (2661 * improving as i32 + 355 * opponent_worsening as i32) * mult / 1024;

        if eval - futility_margin >= beta
            && (tt_move == Move::NONE || tt_capture)
            && !is_mate_score(beta)
            && !is_mate_score(eval)
        {
            return (2 * beta + eval) / 3;
        }
    }

    // -----------------------------------------------------------------------
    // Null move pruning
    // -----------------------------------------------------------------------
    if !pv_node
        && !in_check
        && cut_node
        && eval >= beta
        && !is_mate_score(beta)
        && pos.state().non_pawn_material[us as usize] > 0
        && excluded_move == Move::NONE
        && ply >= info.nmp_min_ply
    {
        let nmp_threshold = beta - 17 * depth - 50 * improving as i32 + 359;
        if eval >= nmp_threshold {
            // Stockfish Classical: R = 4 + depth/6 + min((eval-beta)/200, 3)
            let r = 4 + depth / 6 + ((eval - beta) / 200).min(3);
            let null_depth = (depth - r).max(0);

            // Record null move in stack
            stack[ss].current_move = Move::NONE;
            stack[ss].moved_piece = Piece::NoPiece;
            stack[ss].to_sq = Square::None;

            pos.do_null_move();
            let mut child_pv = Pv::new();
            let null_score = -search(
                pos, info, tt, tables, stack,
                -beta, -beta + 1,
                null_depth, ply + 1,
                false, false,
                &mut child_pv,
                Move::NONE,
            );
            pos.undo_null_move();

            if info.should_stop() {
                return VALUE_ZERO;
            }

            if null_score >= beta && !is_mate_score(null_score) {
                if info.nmp_min_ply > 0 || depth < 16 {
                    return null_score;
                }
                info.nmp_min_ply = ply + 3 * (depth - r) / 4;
                let mut verif_pv = Pv::new();
                let verif_score = search(
                    pos, info, tt, tables, stack,
                    beta - 1, beta,
                    null_depth, ply,
                    false, false,
                    &mut verif_pv,
                    Move::NONE,
                );
                info.nmp_min_ply = 0;

                if verif_score >= beta {
                    return null_score;
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // IIR
    // -----------------------------------------------------------------------
    if !all_node && depth >= 6 && tt_move == Move::NONE {
        depth -= 1;
    }

    // -----------------------------------------------------------------------
    // ProbCut
    // -----------------------------------------------------------------------
    if !pv_node
        && !in_check
        && depth >= 3
        && !is_decisive(beta)
        && excluded_move == Move::NONE
    {
        let prob_cut_beta = beta + 229 - 63 * improving as i32;
        let prob_cut_depth = (depth - 4).max(0);

        let skip_probcut = tt_hit
            && tt_depth >= depth - 4
            && tt_value != VALUE_NONE
            && tt_value < prob_cut_beta;

        if !skip_probcut {
            let see_threshold = prob_cut_beta - eval;
            let ch_ref_pc: &CapturePieceToHistory = unsafe {
                &*(&*tables.capture_history as *const CapturePieceToHistory)
            };
            let mut pc_mp = MovePicker::new_probcut(
                pos, tt_move, see_threshold, ch_ref_pc,
            );

            while let Some(m) = pc_mp.next_move(pos) {
                if !pos.pseudo_legal(m) || !pos.is_legal(m) {
                    continue;
                }

                pos.do_move(m);
                tt.prefetch(pos.state().key);

                let mut pc_score = -quiescence(
                    pos, info, tt, tables, stack,
                    -prob_cut_beta, -prob_cut_beta + 1,
                    ply + 1, -1,
                );

                if pc_score >= prob_cut_beta && prob_cut_depth > 0 {
                    let mut pc_child_pv = Pv::new();
                    pc_score = -search(
                        pos, info, tt, tables, stack,
                        -prob_cut_beta, -prob_cut_beta + 1,
                        prob_cut_depth, ply + 1,
                        false, !cut_node,
                        &mut pc_child_pv,
                        Move::NONE,
                    );
                }

                pos.undo_move(m);

                if pc_score >= prob_cut_beta {
                    tt.store(
                        key,
                        value_to_tt(pc_score, ply),
                        false,
                        Bound::Lower,
                        depth - 3,
                        m,
                        eval,
                    );
                    return pc_score - (prob_cut_beta - beta);
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Small ProbCut
    // -----------------------------------------------------------------------
    if !pv_node
        && tt_hit
        && !is_decisive(beta)
    {
        let small_pc_beta = beta + 416;
        if (tt_bound == Bound::Lower || tt_bound == Bound::Exact)
            && tt_depth >= depth - 4
            && tt_value >= small_pc_beta
            && !is_decisive(tt_value)
        {
            return small_pc_beta;
        }
    }

    // -----------------------------------------------------------------------
    // Move loop using staged MovePicker
    // -----------------------------------------------------------------------

    // Build cont_hists for MovePicker.
    // SAFETY: We use unsafe to detach the lifetime of history table references from
    // `tables`. This is safe because: (1) the tables are heap-allocated and live for the
    // entire search, (2) the specific entries referenced are not modified during the
    // move loop, and (3) MovePicker is dropped before update_all_stats runs.
    let cont_hists = get_cont_hists(stack, ss, &tables.cont_history);
    let (mh_ref, ch_ref, cont_hists_ext, ph_ref, lph_ref):
        (&ButterflyHistory, &CapturePieceToHistory, [Option<&PieceToHistory>; 6],
         &PawnHistoryTable, &LowPlyHistory) = unsafe {
        let mh: &ButterflyHistory = &*(&*tables.main_history as *const ButterflyHistory);
        let ch: &CapturePieceToHistory = &*(&*tables.capture_history as *const CapturePieceToHistory);
        let ch2: [Option<&PieceToHistory>; 6] = std::mem::transmute(cont_hists);
        let ph: &PawnHistoryTable = &*(&*tables.pawn_history as *const PawnHistoryTable);
        let lph: &LowPlyHistory = &*(&*tables.low_ply_history as *const LowPlyHistory);
        (mh, ch, ch2, ph, lph)
    };

    // Get killers for this ply and countermove based on previous move
    let killers = stack[ss].killers;
    let countermove = if ss >= 1 {
        if let Some((prev_piece, prev_to)) = stack[ss - 1].move_context() {
            Move(tables.counter_moves[prev_piece][prev_to].0)
        } else {
            Move::NONE
        }
    } else {
        Move::NONE
    };

    let mut mp = if in_check {
        MovePicker::new_evasion(pos, tt_move, mh_ref, ch_ref, cont_hists_ext)
    } else {
        MovePicker::new(pos, tt_move, depth, ply, mh_ref, ch_ref, cont_hists_ext, ph_ref, lph_ref, killers, countermove)
    };

    let mut best_value = -VALUE_INFINITE;
    let mut best_move = Move::NONE;
    let mut move_count = 0;
    let mut quiets_searched = [(Move::NONE, Piece::NoPiece); MAX_MOVES];
    let mut quiets_count: usize = 0;
    let mut captures_searched = [(Move::NONE, Piece::NoPiece, PieceType::NoPieceType); 64];
    let mut captures_count: usize = 0;
    let mut cutoff_move: Option<(Move, bool)> = None; // (move, is_capture)

    while let Some(m) = mp.next_move(pos) {
        if m == excluded_move {
            continue;
        }

        if !pos.pseudo_legal(m) || !pos.is_legal(m) {
            continue;
        }

        move_count += 1;

        let is_cap = is_capture(pos, m);
        let gives_ck = pos.gives_check(m);
        let moved_piece = pos.piece_on(m.from_sq());
        let new_depth = depth - 1;
        let mut extension = 0i32;



        // -------------------------------------------------------------------
        // Singular extension
        // -------------------------------------------------------------------
        if !root_node
            && m == tt_move
            && excluded_move == Move::NONE
            && depth >= 6 + tt_pv as i32
            && tt_value != VALUE_NONE
            && !is_decisive(tt_value)
            && (tt_bound == Bound::Lower || tt_bound == Bound::Exact)
            && tt_depth >= depth - 3
        {
            let singular_beta = tt_value - 58 * depth / 57;
            let singular_depth = new_depth / 2;

            let mut se_pv = Pv::new();
            let se_score = search(
                pos, info, tt, tables, stack,
                singular_beta - 1, singular_beta,
                singular_depth, ply,
                false, cut_node,
                &mut se_pv,
                m,
            );

            if se_score < singular_beta {
                let double_margin = -4 + 213 * pv_node as i32 - 196 * (!tt_capture) as i32;
                let triple_margin = 73 + 324 * pv_node as i32 - 229 * (!tt_capture) as i32
                    + 87 * tt_pv as i32;

                extension = 1
                    + (se_score < singular_beta - double_margin) as i32
                    + (se_score < singular_beta - triple_margin) as i32;
            } else if se_score >= beta && !is_decisive(se_score) {
                return se_score;
            } else if tt_value >= beta {
                extension = -3;
            } else if cut_node {
                extension = -2;
            }
        }

        // -------------------------------------------------------------------
        // Check extension (only for captures that give check)
        // -------------------------------------------------------------------
        if gives_ck && is_cap && pos.see_ge(m, 0) {
            extension = extension.max(1);
        }

        // -------------------------------------------------------------------
        // Pruning in move loop
        // -------------------------------------------------------------------
        if !root_node
            && !in_check
            && best_value > VALUE_MATED_IN_MAX_PLY
            && pos.state().non_pawn_material[us as usize] > 0
        {
            // Late move pruning (quiets)
            if !is_cap
                && !gives_ck
                && move_count >= (3 + depth * depth) / (2 - improving as i32)
            {
                mp.skip_quiets();
                continue;
            }

            // Capture futility pruning
            if is_cap && !gives_ck {
                let lmr_depth = new_depth - reduction(depth, move_count) / 1024;
                if lmr_depth < 7 {
                    let captured_pt = pos.piece_on(m.to_sq()).piece_type();
                    let futility_value = eval + 235 + 211 * lmr_depth
                        + PIECE_VALUE_MG[captured_pt as usize];
                    if futility_value <= alpha {
                        continue;
                    }
                }
            }

            // SEE pruning for captures (exempt checking captures)
            if is_cap && !gives_ck {
                let see_margin = (185 * depth).max(0);
                if !pos.see_ge(m, -see_margin) {
                    continue;
                }
            }

            // Quiet move pruning
            if !is_cap && !gives_ck {
                let lmr_depth = (new_depth - reduction(depth, move_count) / 1024).max(0);
                if lmr_depth < 13 {
                    let ss_score = stat_score(tables, stack, ss, pos, us, m, moved_piece);
                    let futility_value = eval + 42
                        + 157 * (best_move == Move::NONE) as i32
                        + 120 * lmr_depth
                        + 86 * (eval > alpha) as i32;
                    if futility_value <= alpha && ss_score < 0 {
                        best_value = best_value.max(futility_value);
                        continue;
                    }
                }

                // History pruning
                if depth <= 8 {
                    let h = stat_score(tables, stack, ss, pos, us, m, moved_piece);
                    if h < -3826 * depth {
                        continue;
                    }
                }

                // SEE pruning for quiet moves (exempt quiet checks)
                if depth <= 8 && !gives_ck && !pos.see_ge(m, -(25 * depth * depth)) {
                    continue;
                }
            }
        }

        // Track searched moves for history malus
        if is_cap {
            let cpt = captured_piece_type(pos, m);
            captures_searched[captures_count] = (m, moved_piece, cpt);
            captures_count += 1;
        } else {
            quiets_searched[quiets_count] = (m, moved_piece);
            quiets_count += 1;
        }

        let extended_depth = (new_depth + extension).max(0);

        // Record in stack
        stack[ss].current_move = m;
        stack[ss].moved_piece = moved_piece;
        stack[ss].to_sq = m.to_sq();

        pos.do_move(m);
        tt.prefetch(pos.state().key);

        let mut child_pv = Pv::new();
        let score;

        // -------------------------------------------------------------------
        // LMR + PVS
        // -------------------------------------------------------------------
        if depth >= 2 && move_count > 1 {
            let base_r = reduction(depth, move_count);
            let delta = beta - alpha;

            let mut r = base_r
                + 1182
                - delta * 576 / info.root_delta.max(1);

            if !improving {
                r += base_r * 217 / 512;
            }

            if tt_pv {
                r -= 2823 + pv_node as i32 * 1013
                    + (tt_value != VALUE_NONE && tt_value > alpha) as i32 * 910
                    + (tt_depth >= depth) as i32 * (933 + cut_node as i32 * 979);
            }

            r += 690;
            r -= move_count * 70;

            if cut_node {
                r += 3582 + 1015 * (tt_move == Move::NONE) as i32;
            }

            if tt_capture {
                r += 1075;
            }

            if ss + 1 < stack.len() {
                let child_cutoffs = stack[ss + 1].cutoff_cnt;
                if child_cutoffs > 1 {
                    r += 249 + 1073 * (child_cutoffs > 2) as i32
                        + 1064 * all_node as i32;
                }
            }

            if m == tt_move {
                r -= 2069;
            }

            if is_cap {
                r -= 1024;
            }

            // History-based reduction adjustment (composite stat_score)
            let ss_val = stat_score(tables, stack, ss, pos, us, m, moved_piece);
            r -= ss_val * 454 / 4096;

            if all_node {
                r += r * 276 / (256 * depth + 254);
            }

            let r_plies = (r / 1024).max(0);
            let d = (extended_depth - r_plies).max(1).min(extended_depth + 2) + pv_node as i32;

            let mut s = -search(
                pos, info, tt, tables, stack,
                -alpha - 1, -alpha,
                d, ply + 1,
                false, !cut_node,
                &mut child_pv,
                Move::NONE,
            );

            if s > alpha && d < extended_depth {
                let do_deeper = s > best_value + 50;
                let do_shallower = s < best_value + 9;
                let adjusted_depth = extended_depth
                    + do_deeper as i32
                    - do_shallower as i32;

                if adjusted_depth > d {
                    child_pv.clear();
                    s = -search(
                        pos, info, tt, tables, stack,
                        -alpha - 1, -alpha,
                        adjusted_depth, ply + 1,
                        false, !cut_node,
                        &mut child_pv,
                        Move::NONE,
                    );
                }
            }

            if pv_node && s > alpha {
                child_pv.clear();
                s = -search(
                    pos, info, tt, tables, stack,
                    -beta, -alpha,
                    extended_depth, ply + 1,
                    true, false,
                    &mut child_pv,
                    Move::NONE,
                );
            }

            score = s;
        } else if !pv_node || move_count > 1 {
            let mut s = -search(
                pos, info, tt, tables, stack,
                -alpha - 1, -alpha,
                extended_depth, ply + 1,
                false, !cut_node,
                &mut child_pv,
                Move::NONE,
            );

            if pv_node && s > alpha {
                child_pv.clear();
                s = -search(
                    pos, info, tt, tables, stack,
                    -beta, -alpha,
                    extended_depth, ply + 1,
                    true, false,
                    &mut child_pv,
                    Move::NONE,
                );
            }

            score = s;
        } else {
            score = -search(
                pos, info, tt, tables, stack,
                -beta, -alpha,
                extended_depth, ply + 1,
                true, false,
                &mut child_pv,
                Move::NONE,
            );
        }

        pos.undo_move(m);

        if info.should_stop() {
            return VALUE_ZERO;
        }

        // -------------------------------------------------------------------
        // Update best value / alpha / beta
        // -------------------------------------------------------------------
        if score > best_value {
            best_value = score;

            if score > alpha {
                best_move = m;
                alpha = score;

                pv.update(m, &child_pv);

                if score >= beta {
                    stack[ss].cutoff_cnt += (extension < 2 || pv_node) as i32;
                    cutoff_move = Some((m, is_cap));
                    break;
                }
            }
        }
    }

    // Check for mate/stalemate (move_count == 0 means no legal moves)
    if move_count == 0 {
        pv.clear();
        if excluded_move != Move::NONE {
            return alpha;
        }
        return if in_check { mated_in(ply) } else { VALUE_DRAW };
    }

    // Update history tables on cutoff (MovePicker is now dropped)
    if let Some((_cm, is_cap_cutoff)) = cutoff_move {
        update_all_stats(
            tables, stack, ss, pos, us,
            best_move, depth, ply, is_cap_cutoff,
            &quiets_searched[..quiets_count], &captures_searched[..captures_count],
        );

        // Update killer moves and countermove for quiet cutoffs
        if !is_cap_cutoff {
            // Killer moves: shift and insert
            if stack[ss].killers[0] != best_move {
                stack[ss].killers[1] = stack[ss].killers[0];
                stack[ss].killers[0] = best_move;
            }

            // Countermove: store as refutation of the previous move
            if ss >= 1 {
                if let Some((prev_piece, prev_to)) = stack[ss - 1].move_context() {
                    tables.counter_moves[prev_piece][prev_to] = best_move;
                }
            }
        }
    }

    // Note: Stockfish does NOT regress cutoff scores toward beta.
    // Doing so causes score volatility across depths.

    // Update correction histories when search score differs from static eval
    if !in_check && excluded_move == Move::NONE && !is_decisive(best_value) {
        let corr_bonus = (best_value - raw_eval)
            .clamp(-history::CORRECTION_HISTORY_LIMIT, history::CORRECTION_HISTORY_LIMIT);
        update_correction_histories(tables, stack, ss, pos, us, corr_bonus);
    }

    // TT store
    if excluded_move == Move::NONE {
        let bound = if best_value >= beta {
            Bound::Lower
        } else if best_move != Move::NONE {
            Bound::Exact
        } else {
            Bound::Upper
        };

        let tt_store_value = value_to_tt(best_value, ply);
        tt.store(
            key,
            tt_store_value,
            tt_pv,
            bound,
            depth,
            best_move,
            raw_eval,
        );
    }

    best_value
}

// ---------------------------------------------------------------------------
// Quiescence search
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn quiescence(
    pos: &mut Position,
    info: &mut SearchInfo,
    tt: &TranspositionTable,
    tables: &mut SearchTables,
    stack: &mut [StackEntry],
    mut alpha: Value,
    beta: Value,
    ply: i32,
    qs_depth: i32, // 0 = try captures+checks, <0 = captures only
) -> Value {
    info.nodes += 1;
    if info.nodes % NODE_CHECK_INTERVAL == 0 && info.check_time() {
        info.set_stop();
    }
    if info.should_stop() {
        return VALUE_ZERO;
    }

    if ply > info.sel_depth {
        info.sel_depth = ply;
    }

    if ply >= MAX_SEARCH_PLY {
        return evaluate::evaluate(pos);
    }

    let in_check = pos.in_check();

    // Draw detection in qsearch
    {
        let state = pos.state();
        if state.rule50 >= 100 && !in_check {
            return VALUE_DRAW;
        }
        if state.repetition >= 1 {
            return VALUE_DRAW;
        }
    }

    // TT probe
    let key = pos.state().key;
    let (tt_hit, tt_entry_opt) = tt.probe(key);
    let tt_move = if let Some(ref e) = tt_entry_opt { e.mv() } else { Move::NONE };
    let tt_value = if let Some(ref e) = tt_entry_opt {
        value_from_tt(e.value(), ply)
    } else {
        VALUE_NONE
    };
    let tt_depth = if let Some(ref e) = tt_entry_opt { e.depth() } else { -1 };
    let tt_bound = if let Some(ref e) = tt_entry_opt { e.bound() } else { Bound::None };

    // TT cutoff
    if tt_hit
        && tt_depth >= 0
        && tt_value != VALUE_NONE
    {
        match tt_bound {
            Bound::Exact => return tt_value,
            Bound::Lower if tt_value >= beta => return tt_value,
            Bound::Upper if tt_value <= alpha => return tt_value,
            _ => {}
        }
    }

    // Stand-pat
    let mut best_value;

    if in_check {
        best_value = -VALUE_INFINITE;
    } else {
        let static_eval = if tt_hit {
            let e = tt_entry_opt.as_ref().unwrap();
            if e.eval() != VALUE_NONE { e.eval() } else { evaluate::evaluate(pos) }
        } else {
            evaluate::evaluate(pos)
        };

        best_value = static_eval;

        if best_value >= beta {
            if !is_mate_score(best_value) {
                best_value = (best_value + beta) / 2;
            }
            return best_value;
        }

        if best_value > alpha {
            alpha = best_value;
        }
    }

    let futility_base = if in_check { -VALUE_INFINITE } else { best_value + 351 };

    // Use MovePicker for quiescence
    let ss = ply as usize + SS_OFFSET;
    let cont_hists_qs = get_cont_hists(stack, ss, &tables.cont_history);

    // SAFETY: same as in search() - detach lifetime from tables
    let (mh_qs, ch_qs, cont_qs): (&ButterflyHistory, &CapturePieceToHistory, [Option<&PieceToHistory>; 6]) = unsafe {
        let mh: &ButterflyHistory = &*(&*tables.main_history as *const ButterflyHistory);
        let ch: &CapturePieceToHistory = &*(&*tables.capture_history as *const CapturePieceToHistory);
        let c: [Option<&PieceToHistory>; 6] = std::mem::transmute(cont_hists_qs);
        (mh, ch, c)
    };

    let mut mp = if in_check {
        MovePicker::new_evasion(pos, tt_move, mh_qs, ch_qs, cont_qs)
    } else {
        MovePicker::new_quiescence(pos, tt_move, mh_qs, ch_qs)
    };

    let mut move_count = 0;
    let mut best_move = Move::NONE;

    while let Some(m) = mp.next_move(pos) {
        if !pos.pseudo_legal(m) || !pos.is_legal(m) {
            continue;
        }

        move_count += 1;
        let is_cap = is_capture(pos, m);

        if !in_check && !is_mate_score(futility_base) && m.move_type() != MoveType::Promotion {
            let captured_pt = pos.piece_on(m.to_sq()).piece_type();
            let futility_value = futility_base + PIECE_VALUE_MG[captured_pt as usize];
            if futility_value <= alpha {
                best_value = best_value.max(futility_value);
                continue;
            }
        }

        if !in_check && !is_cap && m.move_type() != MoveType::Promotion {
            continue;
        }

        if is_cap && !pos.see_ge(m, -72) {
            continue;
        }

        // Record in stack
        if ss < stack.len() {
            stack[ss].current_move = m;
            stack[ss].moved_piece = pos.piece_on(m.from_sq());
            stack[ss].to_sq = m.to_sq();
        }

        pos.do_move(m);
        tt.prefetch(pos.state().key);
        let score = -quiescence(pos, info, tt, tables, stack, -beta, -alpha, ply + 1, qs_depth - 1);
        pos.undo_move(m);

        if info.should_stop() {
            return VALUE_ZERO;
        }

        if score > best_value {
            best_value = score;

            if score > alpha {
                best_move = m;
                alpha = score;

                if score >= beta {
                    break;
                }
            }
        }
    }

    // Quiet checks at first ply of qsearch (like Stockfish's DEPTH_QS_CHECKS)
    if !in_check && qs_depth >= 0 && best_value < beta {
        let mut check_moves = MoveList::new();
        crate::movegen::generate_moves(pos, GenType::Quiets, &mut check_moves);
        for i in 0..check_moves.len() {
            let em = &check_moves[i];
            let m = em.mv;
            if !pos.gives_check(m) {
                continue;
            }
            if !pos.pseudo_legal(m) || !pos.is_legal(m) {
                continue;
            }
            // Note: no SEE pruning here — quiet checks that are checkmate
            // would be incorrectly pruned since SEE doesn't account for mate.

            move_count += 1;

            if ss < stack.len() {
                stack[ss].current_move = m;
                stack[ss].moved_piece = pos.piece_on(m.from_sq());
                stack[ss].to_sq = m.to_sq();
            }

            pos.do_move(m);
            tt.prefetch(pos.state().key);
            let score = -quiescence(pos, info, tt, tables, stack, -beta, -alpha, ply + 1, qs_depth - 1);
            pos.undo_move(m);

            if info.should_stop() {
                return VALUE_ZERO;
            }

            if score > best_value {
                best_value = score;
                if score > alpha {
                    best_move = m;
                    alpha = score;
                    if score >= beta {
                        break;
                    }
                }
            }
        }
    }

    if in_check && move_count == 0 {
        return mated_in(ply);
    }

    let bound = if best_value >= beta {
        Bound::Lower
    } else {
        Bound::Upper
    };

    let static_eval_for_tt = if in_check { VALUE_NONE } else { best_value };
    tt.store(key, value_to_tt(best_value, ply), false, bound, 0, best_move, static_eval_for_tt);

    best_value
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bitboard;
    use crate::position::Position;
    use crate::tt::TranspositionTable;

    fn setup() -> (Position, TranspositionTable) {
        bitboard::init();
        init_reductions();
        let mut pos = Position::new();
        pos.set_startpos();
        let tt = TranspositionTable::new(16);
        (pos, tt)
    }

    #[test]
    fn test_search_startpos() {
        let (mut pos, tt) = setup();
        let mut info = SearchInfo::new();
        info.depth_limit = 4;
        info.time_limit_ms = 5000;

        let result = iterative_deepening(&mut pos, &mut info, &tt, 0);
        assert!(result.best_move != Move::NONE, "Search should return a move from starting position");
        assert!(info.nodes > 0, "Search should visit some nodes");
    }

    #[test]
    fn test_search_simple_position() {
        bitboard::init();
        init_reductions();
        let mut pos = Position::new();
        pos.set_fen("8/8/8/8/8/5k2/8/4K2R w - - 0 1");
        let tt = TranspositionTable::new(16);
        let mut info = SearchInfo::new();
        info.depth_limit = 3;
        info.time_limit_ms = 5000;

        let result = iterative_deepening(&mut pos, &mut info, &tt, 0);
        assert!(result.best_move != Move::NONE, "Search should find a move");
    }

    #[test]
    fn test_search_mate_in_one() {
        bitboard::init();
        init_reductions();
        let mut pos = Position::new();
        pos.set_fen("6k1/5ppp/8/8/8/8/8/4R1K1 w - - 0 1");
        let tt = TranspositionTable::new(16);
        let mut info = SearchInfo::new();
        info.depth_limit = 4;
        info.time_limit_ms = 5000;

        let result = iterative_deepening(&mut pos, &mut info, &tt, 0);
        let uci = move_to_uci(result.best_move);
        assert_eq!(uci, "e1e8", "Should find Re8#");
    }

    #[test]
    fn test_search_tables_new() {
        let tables = SearchTables::new();
        assert_eq!(tables.main_history[0][0], 0);
        assert_eq!(tables.capture_history[0][0][0], history::CAPTURE_HISTORY_INIT);
        assert_eq!(tables.low_ply_history[0][0], history::LOW_PLY_HISTORY_INIT);
        assert_eq!(tables.pawn_history[0][0][0], history::PAWN_HISTORY_INIT);
        assert_eq!(tables.corr_pawn[0][0], 0);
    }

    #[test]
    fn test_eval_opening_moves() {
        bitboard::init();
        let fens = [
            ("startpos", "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"),
            ("after h2h3", "rnbqkbnr/pppppppp/8/8/8/7P/PPPPPPP1/RNBQKBNR b KQkq - 0 1"),
            ("after e2e4", "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1"),
            ("after d2d4", "rnbqkbnr/pppppppp/8/8/3P4/8/PPP1PPPP/RNBQKBNR b KQkq d3 0 1"),
            ("after g1f3", "rnbqkbnr/pppppppp/8/8/8/5N2/PPPPPPPP/RNBQKB1R b KQkq - 1 1"),
            ("after h2h4", "rnbqkbnr/pppppppp/8/8/7P/8/PPPPPPP1/RNBQKBNR b KQkq h3 0 1"),
            ("after a2a3", "rnbqkbnr/pppppppp/8/8/8/P7/1PPPPPPP/RNBQKBNR b KQkq - 0 1"),
        ];
        for (name, fen) in &fens {
            let mut pos = Position::new();
            pos.set_fen(fen);
            let score = crate::evaluate::evaluate(&pos);
            let debug = crate::evaluate::evaluate_debug(&pos);
            println!("{}: {} cp -- {}", name, score, debug);
        }
    }
}
