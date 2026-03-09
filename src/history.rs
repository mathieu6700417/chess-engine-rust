// History heuristics
// See docs/06_heuristiques_historiques.md

pub const BUTTERFLY_HISTORY_LIMIT: i32 = 7183;
pub const CAPTURE_HISTORY_LIMIT: i32 = 10692;
pub const PIECE_TO_HISTORY_LIMIT: i32 = 30000;
pub const PAWN_HISTORY_LIMIT: i32 = 8192;
pub const CORRECTION_HISTORY_LIMIT: i32 = 1024;
pub const LOW_PLY_HISTORY_LIMIT: i32 = 7183;
pub const TT_MOVE_HISTORY_LIMIT: i32 = 8192;

pub const CAPTURE_HISTORY_INIT: i32 = -689;
pub const CONTINUATION_HISTORY_INIT: i32 = -541;
pub const LOW_PLY_HISTORY_INIT: i32 = 100;
pub const PAWN_HISTORY_INIT: i32 = -1238;
pub const CONTINUATION_CORRECTION_INIT: i32 = 7;

pub const MAIN_HISTORY_AGING_FACTOR: i32 = 778;

pub fn stats_update(old_value: i32, bonus: i32, limit: i32) -> i32 {
    let clamped = bonus.clamp(-limit, limit);
    old_value + clamped - old_value * clamped.abs() / limit
}

pub const PAWN_HISTORY_SIZE: usize = 8192;
pub const CORRECTION_HISTORY_SIZE: usize = 65536;

pub type ButterflyHistory = [[i32; 65536]; 2];
pub type LowPlyHistory = [[i32; 65536]; 5];
pub type CapturePieceToHistory = [[[i32; 8]; 64]; 16];
pub type PieceToHistory = [[i32; 64]; 16];
pub type PawnHistoryTable = [PieceToHistory; PAWN_HISTORY_SIZE];
pub type CorrectionHistory = [[i32; CORRECTION_HISTORY_SIZE]; 2];
pub type ContinuationCorrectionTable = [[[PieceToHistory; 64]; 16]; 2];

/// Continuation history indices used in scoring/updating (skip index 4)
pub const CONT_HIST_INDICES: [usize; 5] = [0, 1, 2, 3, 5];

// CMHC multipliers
pub const CMHC_MULTIPLIERS: [i32; 7] = [87, 94, 106, 118, 114, 128, 128];

// Continuation weights by ply
pub const CONTINUATION_WEIGHTS: [i32; 6] = [1106, 705, 316, 572, 126, 427];

pub fn update_bonus(depth: i32, is_tt_move: bool, stat_score_parent: i32) -> i32 {
    let base = (124 * depth - 84).min(1376);
    base + 349 * is_tt_move as i32 + stat_score_parent / 32
}

pub fn update_malus(depth: i32) -> i32 {
    (872 * depth - 212).min(2104)
}
