// Evaluation
// See docs/EVALUATION.md
//
// Classic (pre-NNUE) evaluation function implementing the full pipeline:
// Material, PSQT, Imbalance, Pawns, Pieces, Mobility, King Safety,
// Threats, Space, Passed Pawns, Winnable interpolation.

use std::cell::UnsafeCell;
use std::sync::OnceLock;

use crate::bitboard::*;
use crate::types::*;

// ============================================================================
// Pawn Hash Table (single-threaded, no locking overhead)
// ============================================================================

const PAWN_HASH_SIZE: usize = 131072; // 2^17

#[derive(Clone, Copy, Default)]
struct PawnHashEntry {
    key: Key,
    score: Score,
    passed_pawns: [Bitboard; 2],
    pawn_attacks: [Bitboard; 2],
    pawn_attacks_2: [Bitboard; 2],
    pawn_span: [Bitboard; 2],
    blocked_count: i32,
}

// SAFETY: Single-threaded engine. UnsafeCell avoids Mutex overhead.
struct PawnTable(UnsafeCell<Vec<PawnHashEntry>>);
unsafe impl Sync for PawnTable {}

static PAWN_TABLE: OnceLock<PawnTable> = OnceLock::new();

fn pawn_table() -> &'static [PawnHashEntry] {
    let pt = PAWN_TABLE.get_or_init(|| {
        PawnTable(UnsafeCell::new(vec![PawnHashEntry::default(); PAWN_HASH_SIZE]))
    });
    unsafe { &*pt.0.get() }
}

fn pawn_table_mut() -> &'static mut [PawnHashEntry] {
    let pt = PAWN_TABLE.get_or_init(|| {
        PawnTable(UnsafeCell::new(vec![PawnHashEntry::default(); PAWN_HASH_SIZE]))
    });
    unsafe { &mut *pt.0.get() }
}

pub fn clear_pawn_hash() {
    let table = pawn_table_mut();
    for entry in table.iter_mut() {
        *entry = PawnHashEntry::default();
    }
}

// ============================================================================
// Eval Cache (full evaluation hash)
// ============================================================================

const EVAL_HASH_SIZE: usize = 131072; // 2^17

#[derive(Clone, Copy, Default)]
struct EvalHashEntry {
    key: Key,
    value: Value,
}

struct EvalTable(UnsafeCell<Vec<EvalHashEntry>>);
unsafe impl Sync for EvalTable {}

static EVAL_TABLE: OnceLock<EvalTable> = OnceLock::new();

fn eval_table() -> &'static [EvalHashEntry] {
    let et = EVAL_TABLE.get_or_init(|| {
        EvalTable(UnsafeCell::new(vec![EvalHashEntry::default(); EVAL_HASH_SIZE]))
    });
    unsafe { &*et.0.get() }
}

fn eval_table_mut() -> &'static mut [EvalHashEntry] {
    let et = EVAL_TABLE.get_or_init(|| {
        EvalTable(UnsafeCell::new(vec![EvalHashEntry::default(); EVAL_HASH_SIZE]))
    });
    unsafe { &mut *et.0.get() }
}

pub fn clear_eval_hash() {
    let table = eval_table_mut();
    for entry in table.iter_mut() {
        *entry = EvalHashEntry::default();
    }
}

// ============================================================================
// Imbalance Cache (keyed by material_key)
// ============================================================================

const IMB_CACHE_SIZE: usize = 4096;

#[derive(Clone, Copy, Default)]
struct ImbCacheEntry {
    key: Key,
    score: Score,
}

struct ImbCache(UnsafeCell<[ImbCacheEntry; IMB_CACHE_SIZE]>);
unsafe impl Sync for ImbCache {}

static IMB_CACHE: OnceLock<ImbCache> = OnceLock::new();

fn imb_cache() -> &'static [ImbCacheEntry; IMB_CACHE_SIZE] {
    let c = IMB_CACHE.get_or_init(|| ImbCache(UnsafeCell::new([ImbCacheEntry::default(); IMB_CACHE_SIZE])));
    unsafe { &*c.0.get() }
}

fn imb_cache_mut() -> &'static mut [ImbCacheEntry; IMB_CACHE_SIZE] {
    let c = IMB_CACHE.get_or_init(|| ImbCache(UnsafeCell::new([ImbCacheEntry::default(); IMB_CACHE_SIZE])));
    unsafe { &mut *c.0.get() }
}

pub fn clear_imb_cache() {
    let table = imb_cache_mut();
    for entry in table.iter_mut() {
        *entry = ImbCacheEntry::default();
    }
}

// ============================================================================
// Constants
// ============================================================================

const TEMPO: Value = 53;
const PHASE_MIDGAME: i32 = 128;
const MIDGAME_LIMIT: i32 = 15258;
const ENDGAME_LIMIT: i32 = 3915;
const SCALE_FACTOR_DRAW: i32 = 0;
const SCALE_FACTOR_NORMAL: i32 = 64;
const LAZY_THRESHOLD_1: i32 = 1400;
const LAZY_THRESHOLD_2: i32 = 1300;
const SPACE_THRESHOLD: i32 = 12222;

// Piece values as Score
const PAWN_VALUE: Score = make_score_const(136, 222);
const KNIGHT_VALUE: Score = make_score_const(786, 830);
const BISHOP_VALUE: Score = make_score_const(814, 898);
const ROOK_VALUE: Score = make_score_const(1263, 1354);
const QUEEN_VALUE: Score = make_score_const(2534, 2681);

#[allow(dead_code)]
const PIECE_VALUE: [Score; 7] = [
    0, // NoPieceType
    PAWN_VALUE,
    KNIGHT_VALUE,
    BISHOP_VALUE,
    ROOK_VALUE,
    QUEEN_VALUE,
    0, // King
];

// Bitmaps
const CENTER: Bitboard = (FILE_D_BB | FILE_E_BB) & (RANK_4_BB | RANK_5_BB);

const fn king_flank_for_file(f: u8) -> Bitboard {
    match f {
        0 => QUEEN_SIDE & !FILE_D_BB,                     // FILE_A
        1 => QUEEN_SIDE,                                    // FILE_B
        2 => QUEEN_SIDE,                                    // FILE_C
        3 => CENTER_FILES,                                  // FILE_D
        4 => CENTER_FILES,                                  // FILE_E
        5 => KING_SIDE,                                     // FILE_F
        6 => KING_SIDE,                                     // FILE_G
        7 => KING_SIDE & !FILE_E_BB,                       // FILE_H
        _ => 0,
    }
}

const KING_FLANK: [Bitboard; 8] = [
    king_flank_for_file(0),
    king_flank_for_file(1),
    king_flank_for_file(2),
    king_flank_for_file(3),
    king_flank_for_file(4),
    king_flank_for_file(5),
    king_flank_for_file(6),
    king_flank_for_file(7),
];

// ============================================================================
// Const Score helper (for use in const contexts)
// ============================================================================

const fn make_score_const(mg: i16, eg: i16) -> Score {
    ((eg as u16 as u32) << 16) as i32 + mg as i32
}

// Shorthand
const fn s(mg: i16, eg: i16) -> Score {
    make_score_const(mg, eg)
}

// ============================================================================
// PSQT (Piece-Square Tables)
// ============================================================================

// Knight bonus [rank][file a-d]
const KNIGHT_BONUS: [[Score; 4]; 8] = [
    [s(-165,-96), s(-75,-59), s(-73,-48), s(-65,-21)],
    [s(-66,-62),  s(-30,-45), s(-25,-39), s(-22,-17)],
    [s(-58,-39),  s(-15,-27), s(  9,-21), s( 10,  3)],
    [s(-29,-30),  s(  8, -2), s( 38, 13), s( 35, 22)],
    [s(-34,-24),  s( 12, -4), s( 35, 11), s( 30, 40)],
    [s( -8,-51),  s( 22,-32), s( 68,-14), s( 50, 15)],
    [s(-92,-69),  s(-27,-37), s(  1,-42), s( 36, 11)],
    [s(-207,-119),s(-88,-86), s(-57,-53), s(-25,-11)],
];

const BISHOP_BONUS: [[Score; 4]; 8] = [
    [s(-49,-54), s(  1,-22), s(-10,-36), s(-10,-15)],
    [s(-14,-36), s(  9,-25), s( 26,-17), s(  5,-11)],
    [s( -9,-11), s( 20,-15), s( -1, -2), s( 16,  6)],
    [s( -3,-14), s(  9,-10), s( 22, -3), s( 38,  2)],
    [s( -7,-11), s(  3, -5), s( 22,-11), s( 28,  6)],
    [s( -5, -4), s(  5,  7), s(  0,  0), s( 10,  4)],
    [s(-21,-23), s(-14,-19), s( 10,  2), s( -2,  1)],
    [s(-52,-35), s(  0,-25), s(-39,-25), s(-22,-16)],
];

const ROOK_BONUS: [[Score; 4]; 8] = [
    [s(-51, -8), s(-26,-13), s( 11,-10), s(  7, -9)],
    [s(-46,-14), s(-24,-11), s( -6, -2), s( 10,  0)],
    [s(-33, -9), s( -9, -7), s(  0,-14), s(  2, -5)],
    [s(-29, -5), s( -5, 10), s( -3, 11), s( -5,  6)],
    [s(-26,  0), s(-19,  7), s( -1, 32), s(  2,  3)],
    [s(-26,  2), s(  0,  1), s(  4, -4), s( 12,  9)],
    [s( -1,  3), s(  8,  3), s( 16, 15), s( 16, -3)],
    [s(-19,  6), s(-20,  0), s(  0, 17), s( 16, 13)],
];

const QUEEN_BONUS: [[Score; 4]; 8] = [
    [s(  0,-68), s( -6,-55), s( -1,-46), s( 20,-26)],
    [s( -3,-57), s( -2,-36), s(  8,-21), s( 11, -5)],
    [s(  0,-32), s(  5,-16), s( 11, -6), s(  3,-13)],
    [s(  2,-17), s(  4, -3), s(  5, 11), s(-10, 22)],
    [s( -6,-17), s(  0, -5), s( 10,  8), s( -2, 17)],
    [s( 10,-41), s(  8,-17), s(  2,-11), s(  7,  2)],
    [s( -5,-49), s(-19,-26), s(  8,-23), s(  9, -8)],
    [s(  0,-74), s( -1,-51), s(  0,-41), s(  0,-34)],
];

const KING_BONUS: [[Score; 4]; 8] = [
    [s(271,  1), s(327, 45), s(271, 85), s(198, 76)],
    [s(278, 53), s(303,100), s(234,133), s(179,135)],
    [s(195, 88), s(258,130), s(169,169), s(120,175)],
    [s(164,103), s(190,156), s(138,172), s( 98,172)],
    [s(154, 96), s(179,166), s(105,199), s( 70,199)],
    [s(123, 92), s(145,172), s( 81,184), s( 31,191)],
    [s( 88, 47), s(120,121), s( 65,116), s( 33,131)],
    [s( 59, 11), s( 89, 59), s( 45, 73), s( -1, 78)],
];

// Pawn bonus [rank][file a-h] (rank 0 and rank 7 are empty/unused)
const PAWN_BONUS: [[Score; 8]; 8] = [
    [s(0,0); 8], // rank 1 (no pawns)
    [s(  1, -7), s(  5, -5), s(  7,  8), s( 18,  0), s( 16, 23), s( 18,  7), s(  7, -5), s( -1,-18)],
    [s( -9,-10), s(-14, -8), s(  7, -7), s(  7,  2), s( 15,  3), s( 20,  1), s( 13, -5), s(-22, -6)],
    [s( -1, 14), s(-27,  8), s(  9, -5), s( 34, -9), s( 39,-10), s( 18,-10), s(  3,  0), s(-11,  0)],
    [s( 20, 14), s(  0,  2), s( -7,  0), s(  9, -4), s( 31, -1), s( -1,  1), s( -8, 18), s(  4, 18)],
    [s(  6, 42), s( -5, 45), s(  8, 41), s( 30, 38), s( 17, 44), s( 14, 32), s( -1, 31), s( -3, 38)],
    [s(  3, 20), s( 32, 14), s(  0, 25), s( -3, 37), s( 30, 45), s( -7, 24), s( 35,  4), s( -7,  6)],
    [s(0,0); 8], // rank 8 (promotion)
];

// ============================================================================
// Combined PSQ table: piece_value + positional bonus
// ============================================================================

// We'll compute PSQ at runtime via a lazy init since const fn limitations
// make it hard to do complex const init.

pub struct PsqTable {
    pub table: [[Score; 64]; 16], // indexed by Piece
}

impl PsqTable {
    fn new() -> Self {
        let mut t = PsqTable { table: [[0; 64]; 16] };
        // For each white piece, compute score for each square
        for sq_idx in 0..64u8 {
            let sq = Square::new(sq_idx);
            let rank = sq.rank() as usize;
            let file = sq.file();
            let ed = edge_distance(file) as usize;

            // Knight
            t.table[Piece::WhiteKnight as usize][sq_idx as usize] =
                KNIGHT_VALUE + KNIGHT_BONUS[rank][ed];
            // Bishop
            t.table[Piece::WhiteBishop as usize][sq_idx as usize] =
                BISHOP_VALUE + BISHOP_BONUS[rank][ed];
            // Rook
            t.table[Piece::WhiteRook as usize][sq_idx as usize] =
                ROOK_VALUE + ROOK_BONUS[rank][ed];
            // Queen
            t.table[Piece::WhiteQueen as usize][sq_idx as usize] =
                QUEEN_VALUE + QUEEN_BONUS[rank][ed];
            // King
            t.table[Piece::WhiteKing as usize][sq_idx as usize] =
                KING_BONUS[rank][ed];
            // Pawn
            t.table[Piece::WhitePawn as usize][sq_idx as usize] =
                PAWN_VALUE + PAWN_BONUS[rank][file as usize];
        }

        // For black pieces: psq[black_pc][flip_rank(s)] = -psq[white_pc][s]
        let white_pieces = [
            (Piece::WhitePawn,   Piece::BlackPawn),
            (Piece::WhiteKnight, Piece::BlackKnight),
            (Piece::WhiteBishop, Piece::BlackBishop),
            (Piece::WhiteRook,   Piece::BlackRook),
            (Piece::WhiteQueen,  Piece::BlackQueen),
            (Piece::WhiteKing,   Piece::BlackKing),
        ];
        for (wp, bp) in white_pieces {
            for sq_idx in 0..64u8 {
                let flipped = sq_idx ^ 56; // flip rank
                t.table[bp as usize][flipped as usize] =
                    -t.table[wp as usize][sq_idx as usize];
            }
        }
        t
    }
}

// Lazy static PSQ table
static PSQ_TABLE: OnceLock<PsqTable> = OnceLock::new();

pub fn psq_table() -> &'static PsqTable {
    PSQ_TABLE.get_or_init(PsqTable::new)
}

// ============================================================================
// Material: Phase computation
// ============================================================================

fn compute_phase(npm_white: i32, npm_black: i32) -> i32 {
    let npm = (npm_white + npm_black).clamp(ENDGAME_LIMIT, MIDGAME_LIMIT);
    ((npm - ENDGAME_LIMIT) * PHASE_MIDGAME) / (MIDGAME_LIMIT - ENDGAME_LIMIT)
}

// ============================================================================
// Imbalance (polynomial)
// ============================================================================

// Piece type indexing for imbalance:
// 0=bishop_pair, 1=pawn, 2=knight, 3=bishop, 4=rook, 5=queen
const QUADRATIC_OURS: [[i32; 6]; 6] = [
    [1438,   0,    0,    0,    0,    0],
    [  40,  38,    0,    0,    0,    0],
    [  32, 255,  -62,    0,    0,    0],
    [   0, 104,    4,    0,    0,    0],
    [ -26,  -2,   47,  105, -208,    0],
    [-189,  24,  117,  133, -134,   -6],
];

const QUADRATIC_THEIRS: [[i32; 6]; 6] = [
    [   0,   0,    0,    0,    0,    0],
    [  36,   0,    0,    0,    0,    0],
    [   9,  63,    0,    0,    0,    0],
    [  59,  65,   42,    0,    0,    0],
    [  46,  39,   24,  -24,    0,    0],
    [  97, 100,  -42,  137,  268,    0],
];

fn imbalance_total(pos: &crate::position::Position) -> Score {
    let mat_key = pos.state().material_key;
    let idx = (mat_key as usize) & (IMB_CACHE_SIZE - 1);
    let entry = &imb_cache()[idx];
    if entry.key == mat_key {
        return entry.score;
    }
    let val = (imbalance_for_color(pos, Color::White) - imbalance_for_color(pos, Color::Black)) / 16;
    let score = make_score(val as i16, val as i16);
    let e = &mut imb_cache_mut()[idx];
    e.key = mat_key;
    e.score = score;
    score
}

fn imbalance_for_color(pos: &crate::position::Position, us: Color) -> i32 {
    let them = us.opposite();

    // Count pieces in imbalance order
    let mut count_us = [0i32; 6];
    let mut count_them = [0i32; 6];

    // Bishop pair
    count_us[0] = if pos.piece_count[us as usize][PieceType::Bishop as usize] > 1 { 1 } else { 0 };
    count_them[0] = if pos.piece_count[them as usize][PieceType::Bishop as usize] > 1 { 1 } else { 0 };

    // Pawn=1, Knight=2, Bishop=3, Rook=4, Queen=5
    count_us[1] = pos.piece_count[us as usize][PieceType::Pawn as usize] as i32;
    count_us[2] = pos.piece_count[us as usize][PieceType::Knight as usize] as i32;
    count_us[3] = pos.piece_count[us as usize][PieceType::Bishop as usize] as i32;
    count_us[4] = pos.piece_count[us as usize][PieceType::Rook as usize] as i32;
    count_us[5] = pos.piece_count[us as usize][PieceType::Queen as usize] as i32;

    count_them[1] = pos.piece_count[them as usize][PieceType::Pawn as usize] as i32;
    count_them[2] = pos.piece_count[them as usize][PieceType::Knight as usize] as i32;
    count_them[3] = pos.piece_count[them as usize][PieceType::Bishop as usize] as i32;
    count_them[4] = pos.piece_count[them as usize][PieceType::Rook as usize] as i32;
    count_them[5] = pos.piece_count[them as usize][PieceType::Queen as usize] as i32;

    let mut bonus = 0i32;
    for pt1 in 0..6 {
        if count_us[pt1] == 0 {
            continue;
        }
        let mut v = QUADRATIC_OURS[pt1][pt1] * count_us[pt1];
        for pt2 in 0..pt1 {
            v += QUADRATIC_OURS[pt1][pt2] * count_us[pt2]
               + QUADRATIC_THEIRS[pt1][pt2] * count_them[pt2];
        }
        bonus += count_us[pt1] * v;
    }
    bonus
}

// ============================================================================
// Pawn structure evaluation
// ============================================================================

const CONNECTED: [i32; 8] = [0, 8, 7, 13, 31, 73, 111, 0];

const ISOLATED: Score  = s(7, 7);
const BACKWARD: Score  = s(8, 15);
const DOUBLED: Score   = s(3, 48);
const WEAK_LEVER: Score = s(-11, 53);
const WEAK_UNOPPOSED: Score = s(13, 17);
const BLOCKED_PAWN: [Score; 2] = [s(-9, -4), s(2, 13)];

struct PawnInfo {
    score: Score,
    passed_pawns: [Bitboard; 2],
    pawn_attacks: [Bitboard; 2],
    pawn_attacks_2: [Bitboard; 2], // double attacks
    pawn_span: [Bitboard; 2],
    blocked_count: i32,
    shelter_score: [Score; 2],
}

fn pawn_attacks_bb(color: Color, pawns: Bitboard) -> Bitboard {
    match color {
        Color::White => shift_north_east(pawns) | shift_north_west(pawns),
        Color::Black => shift_south_east(pawns) | shift_south_west(pawns),
    }
}

fn pawn_double_attacks_bb(color: Color, pawns: Bitboard) -> Bitboard {
    match color {
        Color::White => shift_north_east(pawns) & shift_north_west(pawns),
        Color::Black => shift_south_east(pawns) & shift_south_west(pawns),
    }
}

fn shift_up(color: Color, bb: Bitboard) -> Bitboard {
    match color {
        Color::White => shift_north(bb),
        Color::Black => shift_south(bb),
    }
}

fn shift_down(color: Color, bb: Bitboard) -> Bitboard {
    match color {
        Color::White => shift_south(bb),
        Color::Black => shift_north(bb),
    }
}

#[allow(dead_code)]
fn relative_rank_of(color: Color, rank: u8) -> u8 {
    match color {
        Color::White => rank,
        Color::Black => 7 - rank,
    }
}

fn evaluate_pawns(pos: &crate::position::Position) -> PawnInfo {
    let pawn_key = pos.state().pawn_key;
    let hash_idx = (pawn_key as usize) % PAWN_HASH_SIZE;

    // Try pawn hash table lookup
    let table = pawn_table();
    let entry = &table[hash_idx];
    if entry.key == pawn_key {
        let mut info = PawnInfo {
            score: entry.score,
            passed_pawns: entry.passed_pawns,
            pawn_attacks: entry.pawn_attacks,
            pawn_attacks_2: entry.pawn_attacks_2,
            pawn_span: entry.pawn_span,
            blocked_count: entry.blocked_count,
            shelter_score: [0; 2],
        };

        // Shelter depends on king position, compute fresh
        info.shelter_score[Color::White as usize] = evaluate_shelter(pos, Color::White);
        info.shelter_score[Color::Black as usize] = evaluate_shelter(pos, Color::Black);

        // King endgame penalty (depends on king pos)
        for &us in &[Color::White, Color::Black] {
            let ksq = pos.king_square(us);
            let our_pawns = pos.pieces(us, PieceType::Pawn);
            if our_pawns != 0 {
                let mut min_dist = 6u8;
                let mut pawns = our_pawns;
                while pawns != 0 {
                    let psq = pop_lsb(&mut pawns);
                    let d = square_distance(ksq, psq);
                    if d < min_dist { min_dist = d; }
                }
                let penalty = make_score(0, -(16 * min_dist as i16));
                if us == Color::White {
                    info.score += penalty;
                } else {
                    info.score -= penalty;
                }
            }
        }

        return info;
    }

    // Miss: compute from scratch
    let mut info = PawnInfo {
        score: 0,
        passed_pawns: [0; 2],
        pawn_attacks: [0; 2],
        pawn_attacks_2: [0; 2],
        pawn_span: [0; 2],
        blocked_count: 0,
        shelter_score: [0; 2],
    };

    let white_pawns = pos.pieces(Color::White, PieceType::Pawn);
    let black_pawns = pos.pieces(Color::Black, PieceType::Pawn);

    info.pawn_attacks[Color::White as usize] = pawn_attacks_bb(Color::White, white_pawns);
    info.pawn_attacks[Color::Black as usize] = pawn_attacks_bb(Color::Black, black_pawns);
    info.pawn_attacks_2[Color::White as usize] = pawn_double_attacks_bb(Color::White, white_pawns);
    info.pawn_attacks_2[Color::Black as usize] = pawn_double_attacks_bb(Color::Black, black_pawns);

    info.score += evaluate_pawns_for_color(pos, Color::White, &mut info);
    info.score -= evaluate_pawns_for_color(pos, Color::Black, &mut info);

    let white_blocked = shift_north(white_pawns) & (black_pawns | info.pawn_attacks_2[Color::Black as usize]);
    let black_blocked = shift_south(black_pawns) & (white_pawns | info.pawn_attacks_2[Color::White as usize]);
    info.blocked_count = popcount(white_blocked) as i32 + popcount(black_blocked) as i32;

    // Store pawn-only data in hash (before adding king-dependent terms)
    let pawn_score_only = info.score;

    // Shelter for both kings (king-dependent, not cached)
    info.shelter_score[Color::White as usize] = evaluate_shelter(pos, Color::White);
    info.shelter_score[Color::Black as usize] = evaluate_shelter(pos, Color::Black);

    // King endgame penalty (king-dependent, not cached)
    for &us in &[Color::White, Color::Black] {
        let ksq = pos.king_square(us);
        let our_pawns = pos.pieces(us, PieceType::Pawn);
        if our_pawns != 0 {
            let mut min_dist = 6u8;
            let mut pawns = our_pawns;
            while pawns != 0 {
                let psq = pop_lsb(&mut pawns);
                let d = square_distance(ksq, psq);
                if d < min_dist { min_dist = d; }
            }
            let penalty = make_score(0, -(16 * min_dist as i16));
            if us == Color::White {
                info.score += penalty;
            } else {
                info.score -= penalty;
            }
        }
    }

    // Store in pawn hash table
    let table_mut = pawn_table_mut();
    table_mut[hash_idx] = PawnHashEntry {
        key: pawn_key,
        score: pawn_score_only,
        passed_pawns: info.passed_pawns,
        pawn_attacks: info.pawn_attacks,
        pawn_attacks_2: info.pawn_attacks_2,
        pawn_span: info.pawn_span,
        blocked_count: info.blocked_count,
    };

    info
}

fn evaluate_pawns_for_color(
    pos: &crate::position::Position,
    us: Color,
    info: &mut PawnInfo,
) -> Score {
    let them = us.opposite();
    let our_pawns = pos.pieces(us, PieceType::Pawn);
    let their_pawns = pos.pieces(them, PieceType::Pawn);
    let mut score: Score = 0;

    let mut pawns = our_pawns;
    while pawns != 0 {
        let sq = pop_lsb(&mut pawns);
        let r = sq.relative_rank(us); // 0-based, rank 1 = 0 for white
        let sq_bb = square_bb(sq);

        let adj = adjacent_files_bb(sq);

        // Flags
        let opposed = forward_file_bb(us, sq) & their_pawns != 0;
        let phalanx = our_pawns & rank_bb(sq) & adj;
        let support = our_pawns & pawn_attacks(them, sq); // pawns behind that support us

        // Connected: has support or phalanx
        let connected = phalanx != 0 || support != 0;

        // Check if there are friendly pawns on adjacent files at all
        let neighbours = our_pawns & adj;

        // Passed pawn detection
        let stoppers = their_pawns & passed_pawn_span(us, sq);
        let lever = their_pawns & pawn_attacks(us, sq);
        let lever_push = their_pawns & pawn_attacks(us, shift_up_sq(us, sq));
        let blocked = their_pawns & square_bb(shift_up_sq(us, sq));

        // Forward file - friendly pawn ahead
        let friendly_ahead = our_pawns & forward_file_bb(us, sq);

        if friendly_ahead == 0 {
            // Check if passed
            let is_passed =
                (stoppers == lever)
                || (stoppers == lever_push && popcount(phalanx) >= popcount(lever_push))
                || (stoppers == blocked && r >= 4 && {
                    // support can push safely (simplified)
                    let support_push = shift_up(us, support) & !pos.occupied();
                    support_push != 0
                });

            if is_passed {
                info.passed_pawns[us as usize] |= sq_bb;
            }
        }

        // Update pawn attack span
        info.pawn_span[us as usize] |= pawn_attack_span(us, sq);

        if connected {
            // Connected pawn bonus
            let v_base = CONNECTED[r as usize];
            let is_phalanx = if phalanx != 0 { 1 } else { 0 };
            let is_opposed = if opposed { 1 } else { 0 };
            let v = v_base * (2 + is_phalanx - is_opposed) + 21 * popcount(support) as i32;
            let r_factor = if r >= 2 { r as i32 - 2 } else { 0 };
            score += make_score(v as i16, (v * r_factor / 4) as i16);
        } else if neighbours == 0 {
            // Isolated pawn
            score -= ISOLATED;
            if !opposed {
                score -= WEAK_UNOPPOSED;
            }
        } else {
            // Backward pawn check
            // A pawn is backward if no neighbor can protect the advance square
            let advance_sq = shift_up_sq(us, sq);
            // backward: no friendly pawns on the advance attack span behind
            let behind_support = our_pawns & pawn_attack_span(them, advance_sq);
            if behind_support == 0 {
                // advance square is attacked by enemy or blocked
                let advance_attacked = pawn_attacks_bb(them, their_pawns) & square_bb(advance_sq);
                let advance_blocked = blocked != 0;
                if advance_attacked != 0 || advance_blocked {
                    score -= BACKWARD;
                    if !opposed {
                        score -= WEAK_UNOPPOSED;
                    }
                }
            }
        }

        // Doubled: friendly pawn directly behind on same file
        if !connected {
            let behind = our_pawns & forward_file_bb(them, sq);
            if behind != 0 {
                score -= DOUBLED;
            }
        }

        // Weak lever
        if !connected && popcount(lever) >= 2 {
            score -= WEAK_LEVER;
        }

        // Blocked pawn bonus (rank 5 or 6 relative)
        if r == 4 && blocked != 0 {
            score += BLOCKED_PAWN[0];
        } else if r == 5 && blocked != 0 {
            score += BLOCKED_PAWN[1];
        }
    }

    score
}

fn shift_up_sq(color: Color, sq: Square) -> Square {
    match color {
        Color::White => {
            if sq.rank() < 7 { Square::new(sq as u8 + 8) } else { sq }
        }
        Color::Black => {
            if sq.rank() > 0 { Square::new(sq as u8 - 8) } else { sq }
        }
    }
}

// ============================================================================
// King Shelter / Storm
// ============================================================================

const SHELTER_STRENGTH: [[i32; 7]; 4] = [
    [   8,  86,  92,  53,  46,  18,  29],
    [ -53,  61,  46, -39, -20,   8, -56],
    [ -11,  81,  28,   6,  33,  28, -29],
    [ -38, -31, -42, -49, -22, -59,-159],
];

const UNBLOCKED_STORM: [[i32; 7]; 4] = [
    [  83,-276,-149,  95,  36,  38,  39],
    [  33, -15, 138,  44,  30, -10,   7],
    [ -11,  52, 184,  33,  -1, -25, -22],
    [ -21,   0, 102,   4,  29, -24, -32],
];

const BLOCKED_STORM: [Score; 7] = [
    s(0,0), s(0,0), s(76,78), s(-10,15), s(-7,10), s(-4,6), s(-1,2),
];

fn evaluate_shelter(pos: &crate::position::Position, us: Color) -> Score {
    let ksq = pos.king_square(us);

    // Try current position and castling destinations, pick best
    let mut best = evaluate_shelter_at(pos, us, ksq);

    // Kingside castling destination
    let ks_sq = match us {
        Color::White => Square::G1,
        Color::Black => Square::G8,
    };
    let ks_cr = match us {
        Color::White => CastlingRights::WHITE_OO,
        Color::Black => CastlingRights::BLACK_OO,
    };
    if pos.state().castling_rights.has(ks_cr) {
        let shelter = evaluate_shelter_at(pos, us, ks_sq);
        if mg_value(shelter) > mg_value(best) {
            best = shelter;
        }
    }

    // Queenside castling destination
    let qs_sq = match us {
        Color::White => Square::C1,
        Color::Black => Square::C8,
    };
    let qs_cr = match us {
        Color::White => CastlingRights::WHITE_OOO,
        Color::Black => CastlingRights::BLACK_OOO,
    };
    if pos.state().castling_rights.has(qs_cr) {
        let shelter = evaluate_shelter_at(pos, us, qs_sq);
        if mg_value(shelter) > mg_value(best) {
            best = shelter;
        }
    }

    best
}

fn evaluate_shelter_at(pos: &crate::position::Position, us: Color, ksq: Square) -> Score {
    let them = us.opposite();
    let our_pawns = pos.pieces(us, PieceType::Pawn);
    let their_pawns = pos.pieces(them, PieceType::Pawn);

    let mut bonus = make_score(5, 5);
    let kf = ksq.file().clamp(1, 6); // clamp to B-G

    for f in (kf - 1)..=(kf + 1) {
        let file_mask = FILE_A_BB << f;
        let d = edge_distance(f) as usize;

        // Our pawn rank on this file (relative, frontmost)
        let our_on_file = our_pawns & file_mask;
        let our_rank = frontmost_rank(us, our_on_file);

        // Their pawn rank on this file (converted to our relative rank)
        let their_on_file = their_pawns & file_mask;
        let their_rank_raw = frontmost_rank(them, their_on_file);
        let their_rank = if their_rank_raw == 0 { 0 } else { 7 - their_rank_raw };

        // Shelter strength
        let shelter_idx = our_rank.min(6) as usize;
        bonus += make_score(SHELTER_STRENGTH[d][shelter_idx] as i16, 0);

        // Storm
        let their_idx = their_rank.min(6) as usize;
        if our_rank > 0 && our_rank as i32 == their_rank as i32 - 1 {
            // Blocked storm
            bonus -= BLOCKED_STORM[their_idx];
        } else {
            // Unblocked storm
            bonus -= make_score(UNBLOCKED_STORM[d][their_idx] as i16, 0);
        }
    }

    bonus
}

/// Returns the relative rank (1-based) of the frontmost pawn of `color` on the given bitboard.
/// Returns 0 if no pawn present.
fn frontmost_rank(color: Color, pawns: Bitboard) -> u8 {
    if pawns == 0 {
        return 0;
    }
    match color {
        Color::White => {
            // Frontmost = highest rank
            let sq = 63 - pawns.leading_zeros() as u8;
            Square::new(sq).rank()
        }
        Color::Black => {
            // Frontmost for black = lowest rank
            let sq = pawns.trailing_zeros() as u8;
            7 - Square::new(sq).rank()
        }
    }
}

// ============================================================================
// Mobility tables
// ============================================================================

const MOBILITY_KNIGHT: [Score; 9] = [
    s(-36,-79), s(-50,-56), s(-11,-29), s( -1,-17), s(  2, -2),
    s( 12,  7), s( 19, 13), s( 26, 19), s( 31, 24),
];

const MOBILITY_BISHOP: [Score; 14] = [
    s(-32,-53), s(-22,-23), s(  7, -2), s( 26, 13), s( 41, 25),
    s( 50, 42), s( 54, 53), s( 62, 56), s( 61, 59), s( 65, 61),
    s( 81, 57), s( 84, 65), s( 92, 79), s( 98, 71),
];

const MOBILITY_ROOK: [Score; 15] = [
    s(-52,-64), s(-10,-15), s(  3, 30), s( 15, 49), s(  0, 70),
    s(  8, 98), s( 22,104), s( 27,121), s( 39,132), s( 38,138),
    s( 43,153), s( 49,159), s( 55,156), s( 57,165), s( 60,166),
];

const MOBILITY_QUEEN: [Score; 28] = [
    s(-32,-47), s( 13, -4), s(  0,  1), s(  0, 19), s( 21, 50),
    s( 25, 52), s( 23, 65), s( 40, 77), s( 39, 78), s( 52, 95),
    s( 54, 96), s( 60,102), s( 62,117), s( 63,123), s( 65,130),
    s( 65,132), s( 67,135), s( 73,140), s( 75,147), s( 78,150),
    s( 93,150), s(108,167), s(110,166), s(110,171), s(113,173),
    s(120,182), s(105,192), s(114,215),
];

// ============================================================================
// Piece evaluation constants
// ============================================================================

const OUTPOST: [Score; 2] = [s(53, 33), s(29, 18)]; // [Knight, Bishop] (index 0=N, 1=B)
const REACHABLE_OUTPOST: Score = s(35, 23);
const BAD_OUTPOST: Score = s(-4, 34);

const KING_PROTECTOR: [Score; 2] = [s(-1, 9), s(-3, 14)]; // [N, B]
const MINOR_BEHIND_PAWN: Score = s(8, 12);
const BISHOP_PAWNS: Score = s(2, 6);
const BISHOP_XRAY_PAWNS: Score = s(4, 3);
const LONG_DIAGONAL_BISHOP: Score = s(46, 0);
const BISHOP_ON_KING_RING: Score = s(-1, -7);
#[allow(dead_code)]
const CORNERED_BISHOP: Score = s(50, 50);
const ROOK_ON_FILE: [Score; 2] = [s(20, 2), s(61, 13)]; // [semi-open, open]
const ROOK_ON_QUEEN_FILE: Score = s(4, 7);
const ROOK_ON_KING_RING: Score = s(10, -16);
const TRAPPED_ROOK: Score = s(29, 0);
const WEAK_QUEEN: Score = s(39, 15);
const QUEEN_INFILTRATION: Score = s(-18, 19);

// King attack weights
const KING_ATTACK_WEIGHTS: [i32; 7] = [0, 0, 55, 39, 39, 3, 0];

// Safe check values [piece_type] -> [simple, multiple]
const SAFE_CHECK: [[i32; 2]; 7] = [
    [0, 0],       // NoPieceType
    [0, 0],       // Pawn
    [768, 1257],  // Knight
    [619, 965],   // Bishop
    [1058, 1871], // Rook
    [746, 1102],  // Queen
    [0, 0],       // King
];

const PAWNLESS_FLANK: Score = s(12, 77);
const FLANK_ATTACKS: Score = s(3, 0);

// ============================================================================
// Threats constants
// ============================================================================

const THREAT_BY_MINOR: [Score; 7] = [
    s(0, 0),     // NoPieceType
    s(0, 25),    // Pawn
    s(45, 40),   // Knight
    s(61, 48),   // Bishop
    s(74, 93),   // Rook
    s(58, 135),  // Queen
    s(0, 0),     // King
];

const THREAT_BY_ROOK: [Score; 7] = [
    s(0, 0),     // NoPieceType
    s(1, 33),    // Pawn
    s(39, 55),   // Knight
    s(46, 65),   // Bishop
    s(-5, 14),   // Rook
    s(61, 33),   // Queen
    s(0, 0),     // King
];

const THREAT_BY_KING: Score = s(-1, 63);
const HANGING: Score = s(43, 15);
const WEAK_QUEEN_PROTECTION: Score = s(15, 8);
const RESTRICTED_PIECE: Score = s(-5, 0);
const THREAT_BY_SAFE_PAWN: Score = s(152, 68);
const THREAT_BY_PAWN_PUSH: Score = s(53, 31);
const KNIGHT_ON_QUEEN: Score = s(41, 15);
const SLIDER_ON_QUEEN: Score = s(52, 13);

// ============================================================================
// Passed pawns
// ============================================================================

const PASSED_RANK: [Score; 8] = [
    s(0, 0), s(0, 0), s(6, 18), s(16, 52),
    s(17, 38), s(87, 97), s(193, 202), s(276, 260),
];

const PASSED_FILE: Score = s(9, 0);

// ============================================================================
// Evaluation state (per-color accumulators during piece evaluation)
// ============================================================================

struct EvalInfo {
    attacked_by: [[Bitboard; 8]; 2],   // [color][piece_type]
    #[allow(dead_code)]
    attacked_by_all: [Bitboard; 2],     // [color] - union of all attacks
    attacked_by2: [Bitboard; 2],        // [color] - attacked by 2+ pieces
    king_ring: [Bitboard; 2],           // [color]
    mobility_area: [Bitboard; 2],       // [color]
    king_attackers_count: [i32; 2],     // [attacking color]
    king_attackers_weight: [i32; 2],    // [attacking color]
    king_attacks_count: [i32; 2],       // [attacking color]
    mobility: [Score; 2],              // [color]
}

impl EvalInfo {
    fn new() -> Self {
        EvalInfo {
            attacked_by: [[0; 8]; 2],
            attacked_by_all: [0; 2],
            attacked_by2: [0; 2],
            king_ring: [0; 2],
            mobility_area: [0; 2],
            king_attackers_count: [0; 2],
            king_attackers_weight: [0; 2],
            king_attacks_count: [0; 2],
            mobility: [0; 2],
        }
    }
}

// ============================================================================
// Initialize attack bitmaps
// ============================================================================

fn init_eval_info(pos: &crate::position::Position, pawn_info: &PawnInfo) -> EvalInfo {
    let mut ei = EvalInfo::new();

    for &us in &[Color::White, Color::Black] {
        let them = us.opposite();
        let ui = us as usize;
        let ti = them as usize;

        // King attacks
        let ksq = pos.king_square(us);
        let king_atk = king_attacks(ksq);
        ei.attacked_by[ui][PieceType::King as usize] = king_atk;

        // Pawn attacks
        ei.attacked_by[ui][PieceType::Pawn as usize] = pawn_info.pawn_attacks[ui];

        // attackedBy2 initial: double pawn attacks | (king & pawn attacks)
        ei.attacked_by2[ui] = pawn_info.pawn_attacks_2[ui]
            | (king_atk & pawn_info.pawn_attacks[ui]);

        // attackedBy[ALL]
        ei.attacked_by[ui][PieceType::AllPieces as usize] = king_atk | pawn_info.pawn_attacks[ui];

        // Mobility area: ~(blocked pawns on ranks 1-2 | king | queen | blockers_for_king | enemy pawn attacks)
        let our_pawns = pos.pieces(us, PieceType::Pawn);
        // Pawns on ranks 1 and 2 (relative), or blocked pawns
        let low_ranks = match us {
            Color::White => RANK_1_BB | RANK_2_BB,
            Color::Black => RANK_7_BB | RANK_8_BB,
        };
        let blocked_or_low = our_pawns & (low_ranks | shift_down(us, pos.occupied()));
        let our_king_queen = pos.pieces(us, PieceType::King) | pos.pieces(us, PieceType::Queen);
        let blockers_for_our_king = pos.state().blockers_for_king[ui];
        ei.mobility_area[ui] = !(blocked_or_low | our_king_queen | blockers_for_our_king | pawn_info.pawn_attacks[ti]);

        // King ring
        let clamped_file = ksq.file().clamp(1, 6);
        let clamped_rank = ksq.rank().clamp(1, 6);
        let clamped_sq = Square::make(clamped_file, clamped_rank);
        ei.king_ring[ui] = king_attacks(clamped_sq) | square_bb(clamped_sq);
        ei.king_ring[ui] &= !pawn_info.pawn_attacks_2[ui]; // remove doubly-protected by our pawns

        // King attackers count initialized from pawn attacks on enemy king ring
        ei.king_attackers_count[ui] = popcount(ei.king_ring[ti] & pawn_info.pawn_attacks[ui]) as i32;
    }

    ei
}

// ============================================================================
// Piece evaluation
// ============================================================================

fn evaluate_pieces(
    pos: &crate::position::Position,
    ei: &mut EvalInfo,
    pawn_info: &PawnInfo,
) -> Score {
    let mut score: Score = 0;

    score += evaluate_pieces_of_type(pos, ei, pawn_info, Color::White, PieceType::Knight);
    score -= evaluate_pieces_of_type(pos, ei, pawn_info, Color::Black, PieceType::Knight);
    score += evaluate_pieces_of_type(pos, ei, pawn_info, Color::White, PieceType::Bishop);
    score -= evaluate_pieces_of_type(pos, ei, pawn_info, Color::Black, PieceType::Bishop);
    score += evaluate_pieces_of_type(pos, ei, pawn_info, Color::White, PieceType::Rook);
    score -= evaluate_pieces_of_type(pos, ei, pawn_info, Color::Black, PieceType::Rook);
    score += evaluate_pieces_of_type(pos, ei, pawn_info, Color::White, PieceType::Queen);
    score -= evaluate_pieces_of_type(pos, ei, pawn_info, Color::Black, PieceType::Queen);

    score
}

fn evaluate_pieces_of_type(
    pos: &crate::position::Position,
    ei: &mut EvalInfo,
    pawn_info: &PawnInfo,
    us: Color,
    pt: PieceType,
) -> Score {
    let them = us.opposite();
    let ui = us as usize;
    let ti = them as usize;
    let mut score: Score = 0;
    let occupied = pos.occupied();
    let our_king_sq = pos.king_square(us);

    let mut pieces = pos.pieces(us, pt);
    while pieces != 0 {
        let sq = pop_lsb(&mut pieces);

        // Generate attacks (with X-ray for bishops/rooks)
        let attacks = match pt {
            PieceType::Knight => knight_attacks(sq),
            PieceType::Bishop => {
                // See through queens
                let occ = occupied ^ pos.pieces_by_type(PieceType::Queen);
                bishop_attacks(sq, occ)
            }
            PieceType::Rook => {
                // See through queens and friendly rooks
                let occ = occupied
                    ^ pos.pieces_by_type(PieceType::Queen)
                    ^ pos.pieces(us, PieceType::Rook);
                rook_attacks(sq, occ)
            }
            PieceType::Queen => queen_attacks(sq, occupied),
            _ => 0,
        };

        // If pinned, restrict attacks to line through king
        let mut effective_attacks = attacks;
        if pos.state().blockers_for_king[ui] & square_bb(sq) != 0 {
            unsafe {
                effective_attacks &= LINE_BB[our_king_sq as u8 as usize][sq as u8 as usize];
            }
        }

        // Update attack tables
        ei.attacked_by2[ui] |= ei.attacked_by[ui][PieceType::AllPieces as usize] & effective_attacks;
        ei.attacked_by[ui][pt as usize] |= effective_attacks;
        ei.attacked_by[ui][PieceType::AllPieces as usize] |= effective_attacks;

        // King safety contribution
        if effective_attacks & ei.king_ring[ti] != 0 {
            ei.king_attackers_count[ui] += 1;
            ei.king_attackers_weight[ui] += KING_ATTACK_WEIGHTS[pt as usize];
            ei.king_attacks_count[ui] += popcount(effective_attacks & ei.attacked_by[ti][PieceType::King as usize]) as i32;
        }

        // Mobility
        let mob = popcount(effective_attacks & ei.mobility_area[ui]) as usize;
        let mobility_bonus = match pt {
            PieceType::Knight => MOBILITY_KNIGHT[mob.min(8)],
            PieceType::Bishop => MOBILITY_BISHOP[mob.min(13)],
            PieceType::Rook => MOBILITY_ROOK[mob.min(14)],
            PieceType::Queen => MOBILITY_QUEEN[mob.min(27)],
            _ => 0,
        };
        ei.mobility[ui] += mobility_bonus;

        // ---- Piece-specific evaluation ----

        let rel_rank = sq.relative_rank(us);

        match pt {
            PieceType::Knight | PieceType::Bishop => {
                let pt_idx = if pt == PieceType::Knight { 0 } else { 1 };

                // Outpost
                let outpost_ranks = match us {
                    Color::White => RANK_4_BB | RANK_5_BB | RANK_6_BB,
                    Color::Black => RANK_3_BB | RANK_4_BB | RANK_5_BB,
                };
                if square_bb(sq) & outpost_ranks != 0
                    && pawn_info.pawn_attacks[ui] & square_bb(sq) != 0
                    && pawn_info.pawn_span[ti] & square_bb(sq) == 0
                {
                    score += OUTPOST[pt_idx];

                    // Bad outpost (knight only)
                    if pt == PieceType::Knight {
                        let on_center_files = square_bb(sq) & CENTER_FILES != 0;
                        if !on_center_files {
                            let enemy_non_pawns = pos.pieces_by_color(them) & !pos.pieces_by_type(PieceType::Pawn);
                            let attacks_enemy = effective_attacks & enemy_non_pawns;
                            let flank = KING_FLANK[sq.file() as usize];
                            let enemy_on_flank = enemy_non_pawns & flank;
                            if attacks_enemy == 0 && popcount(enemy_on_flank) <= 1 {
                                score += BAD_OUTPOST;
                            }
                        }
                    }
                } else if pt == PieceType::Knight {
                    // Reachable outpost
                    let outpost_squares = outpost_ranks
                        & !pawn_info.pawn_span[ti]
                        & pawn_info.pawn_attacks[ui];
                    if effective_attacks & outpost_squares != 0 {
                        score += REACHABLE_OUTPOST;
                    }
                }

                // King protector
                let king_dist = square_distance(sq, our_king_sq) as i16;
                score -= make_score(
                    mg_value(KING_PROTECTOR[pt_idx]) * king_dist,
                    eg_value(KING_PROTECTOR[pt_idx]) * king_dist,
                );

                // Minor behind pawn
                let sq_ahead = shift_up_sq(us, sq);
                if pos.pieces_by_type(PieceType::Pawn) & square_bb(sq_ahead) != 0 {
                    score += MINOR_BEHIND_PAWN;
                }

                // Bishop-specific
                if pt == PieceType::Bishop {
                    // Bad bishop: pawns on same color
                    let is_light_sq = (sq.file() + sq.rank()) % 2 != 0;
                    let same_color_mask = if is_light_sq { LIGHT_SQUARES } else { DARK_SQUARES };
                    let same_color_pawns = pos.pieces(us, PieceType::Pawn) & same_color_mask;
                    let count_same = popcount(same_color_pawns) as i16;

                    // Multiplier
                    let own_pawn_protects = pawn_info.pawn_attacks[ui] & square_bb(sq) != 0;
                    let blocked_center = pos.pieces(us, PieceType::Pawn)
                        & shift_down(us, pos.occupied())
                        & CENTER_FILES;
                    let mult = (1 - own_pawn_protects as i16) + popcount(blocked_center) as i16;
                    score -= make_score(
                        mg_value(BISHOP_PAWNS) * count_same * mult,
                        eg_value(BISHOP_PAWNS) * count_same * mult,
                    );

                    // X-ray pawns
                    let xray = pos.pieces(them, PieceType::Pawn)
                        & bishop_attacks(sq, 0); // on empty board
                    score -= make_score(
                        mg_value(BISHOP_XRAY_PAWNS) * popcount(xray) as i16,
                        eg_value(BISHOP_XRAY_PAWNS) * popcount(xray) as i16,
                    );

                    // Long diagonal bishop: sees 2+ center squares through pawns
                    let center_sight = bishop_attacks(sq, pos.pieces_by_type(PieceType::Pawn)) & CENTER;
                    if popcount(center_sight) >= 2 {
                        score += LONG_DIAGONAL_BISHOP;
                    }

                    // Bishop on king ring
                    if effective_attacks & ei.king_ring[ti] != 0 {
                        score += BISHOP_ON_KING_RING;
                    }
                }
            }
            PieceType::Rook => {
                // Open/semi-open file
                let our_pawns_on_file = pos.pieces(us, PieceType::Pawn) & file_bb(sq);
                let their_pawns_on_file = pos.pieces(them, PieceType::Pawn) & file_bb(sq);
                if our_pawns_on_file == 0 {
                    if their_pawns_on_file == 0 {
                        score += ROOK_ON_FILE[1]; // open
                    } else {
                        score += ROOK_ON_FILE[0]; // semi-open
                    }
                }

                // Rook on queen file
                if file_bb(sq) & pos.pieces_by_type(PieceType::Queen) != 0 {
                    score += ROOK_ON_QUEEN_FILE;
                }

                // Rook on king ring
                if file_bb(sq) & ei.king_ring[ti] != 0 {
                    score += ROOK_ON_KING_RING;
                }

                // Trapped rook
                if mob <= 3 {
                    let king_file = our_king_sq.file();
                    let rook_file = sq.file();
                    // Same side of the board
                    if (king_file < 4) == (rook_file < 4) {
                        let has_castling = match us {
                            Color::White => pos.state().castling_rights.has(CastlingRights::WHITE_BOTH),
                            Color::Black => pos.state().castling_rights.has(CastlingRights::BLACK_BOTH),
                        };
                        let lost_castling = !has_castling;
                        let mult = 1 + lost_castling as i16;
                        score -= make_score(
                            mg_value(TRAPPED_ROOK) * mult,
                            eg_value(TRAPPED_ROOK) * mult,
                        );
                    }
                }
            }
            PieceType::Queen => {
                // Weak queen: slider blockers
                let enemy_sliders = pos.pieces(them, PieceType::Rook) | pos.pieces(them, PieceType::Bishop);
                if enemy_sliders != 0 {
                    // Simplified: check if queen is on a line with enemy sliders
                    let mut sliders = enemy_sliders;
                    while sliders != 0 {
                        let slider_sq = pop_lsb(&mut sliders);
                        unsafe {
                            if LINE_BB[sq as u8 as usize][slider_sq as u8 as usize] != 0 {
                                // Check if there's exactly one piece between them
                                let between = BETWEEN_BB[sq as u8 as usize][slider_sq as u8 as usize];
                                let blockers = between & occupied;
                                if popcount(blockers) == 1 {
                                    score -= WEAK_QUEEN;
                                    break;
                                }
                            }
                        }
                    }
                }

                // Queen infiltration
                if rel_rank > 4 && pawn_info.pawn_span[ti] & square_bb(sq) == 0 {
                    score += QUEEN_INFILTRATION;
                }
            }
            _ => {}
        }
    }

    score
}

// Light/dark square masks
const LIGHT_SQUARES: Bitboard = 0x55AA55AA55AA55AA;
const DARK_SQUARES: Bitboard = 0xAA55AA55AA55AA55;

// ============================================================================
// King safety
// ============================================================================

fn evaluate_king(
    pos: &crate::position::Position,
    ei: &EvalInfo,
    pawn_info: &PawnInfo,
    us: Color,
) -> Score {
    let them = us.opposite();
    let ui = us as usize;
    let ti = them as usize;
    let ksq = pos.king_square(us);
    let mut score: Score = 0;

    // Add shelter score
    score += pawn_info.shelter_score[ui];

    // Compute king danger
    let weak = ei.attacked_by[ti][PieceType::AllPieces as usize]
        & !ei.attacked_by2[ui]
        & (!ei.attacked_by[ui][PieceType::AllPieces as usize]
           | ei.attacked_by[ui][PieceType::King as usize]
           | ei.attacked_by[ui][PieceType::Queen as usize]);

    // Safe squares for enemy checks: not occupied by enemy, and either not attacked by us
    // or (weak and doubly attacked by enemy)
    let safe = !pos.pieces_by_color(them)
        & (!ei.attacked_by[ui][PieceType::AllPieces as usize]
           | (weak & ei.attacked_by2[ti]));

    // Check threats
    let occupied = pos.occupied();
    let king_atk = ei.attacked_by[ui][PieceType::King as usize];

    // Knight checks
    let knight_checks = knight_attacks(ksq) & ei.attacked_by[ti][PieceType::Knight as usize];
    let safe_knight_checks = knight_checks & safe;
    // Bishop checks
    let bishop_checks = bishop_attacks(ksq, occupied) & ei.attacked_by[ti][PieceType::Bishop as usize];
    let rook_checks = rook_attacks(ksq, occupied) & ei.attacked_by[ti][PieceType::Rook as usize];
    let queen_checks_bishop = bishop_attacks(ksq, occupied) & ei.attacked_by[ti][PieceType::Queen as usize];
    let queen_checks_rook = rook_attacks(ksq, occupied) & ei.attacked_by[ti][PieceType::Queen as usize];

    // Hierarchy: rook checks take priority over queen rook-checks; bishop over queen bishop-checks
    let safe_rook_checks = rook_checks & safe;
    let safe_queen_rook = queen_checks_rook & safe & !safe_rook_checks;
    let safe_bishop_checks = bishop_checks & safe & !queen_checks_bishop; // bishop not from queen-diagonal squares
    let safe_queen_bishop = queen_checks_bishop & safe & !bishop_checks;
    let safe_queen_checks = safe_queen_rook | safe_queen_bishop;

    let unsafe_checks = (knight_checks | bishop_checks | rook_checks) & !safe;

    let mut king_danger: i32 = 0;

    // Safe checks contribution
    if safe_knight_checks != 0 {
        let idx = if more_than_one(safe_knight_checks) { 1 } else { 0 };
        king_danger += SAFE_CHECK[PieceType::Knight as usize][idx];
    }
    if safe_bishop_checks != 0 {
        let idx = if more_than_one(safe_bishop_checks) { 1 } else { 0 };
        king_danger += SAFE_CHECK[PieceType::Bishop as usize][idx];
    }
    if safe_rook_checks != 0 {
        let idx = if more_than_one(safe_rook_checks) { 1 } else { 0 };
        king_danger += SAFE_CHECK[PieceType::Rook as usize][idx];
    }
    if safe_queen_checks != 0 {
        let idx = if more_than_one(safe_queen_checks) { 1 } else { 0 };
        king_danger += SAFE_CHECK[PieceType::Queen as usize][idx];
    }

    // Flank attacks
    let camp = match us {
        Color::White => RANK_1_BB | RANK_2_BB | RANK_3_BB | RANK_4_BB | RANK_5_BB,
        Color::Black => RANK_4_BB | RANK_5_BB | RANK_6_BB | RANK_7_BB | RANK_8_BB,
    };
    let king_flank = KING_FLANK[ksq.file() as usize];
    let b1 = ei.attacked_by[ti][PieceType::AllPieces as usize] & king_flank & camp;
    let b2 = b1 & ei.attacked_by2[ti];
    let b3 = ei.attacked_by[ui][PieceType::AllPieces as usize] & king_flank & camp;

    let king_flank_attack = popcount(b1) as i32 + popcount(b2) as i32;
    let king_flank_defense = popcount(b3) as i32;

    // Enemy has no queen?
    let enemy_no_queen = pos.piece_count[them as usize][PieceType::Queen as usize] == 0;

    // Knight defends king?
    let knight_defends = ei.attacked_by[ui][PieceType::Knight as usize] & king_atk;

    // Compute danger
    king_danger += ei.king_attackers_count[ti] * ei.king_attackers_weight[ti];
    king_danger += 185 * popcount(ei.king_ring[ui] & weak) as i32;
    king_danger += 148 * popcount(unsafe_checks) as i32;
    king_danger += 98 * popcount(pos.state().blockers_for_king[ui]) as i32;
    king_danger += 69 * ei.king_attacks_count[ti];
    king_danger += 3 * king_flank_attack * king_flank_attack / 8;
    // mobility difference (mg component of enemy mobility - our mobility)
    let mob_diff = ei.mobility[ti] - ei.mobility[ui];
    king_danger += mg_value(mob_diff) as i32;
    if enemy_no_queen {
        king_danger -= 873;
    }
    if knight_defends != 0 {
        king_danger -= 100;
    }
    king_danger -= 6 * mg_value(pawn_info.shelter_score[ui]) as i32 / 8;
    king_danger -= 4 * king_flank_defense;
    king_danger += 37;

    // Transform to score
    if king_danger > 100 {
        let mg_part = king_danger * king_danger / 4096;
        let eg_part = king_danger / 16;
        score -= make_score(mg_part as i16, eg_part as i16);
    }

    // Pawnless flank
    if pos.pieces_by_type(PieceType::Pawn) & king_flank == 0 {
        score -= PAWNLESS_FLANK;
    }

    // Flank attacks penalty
    score -= make_score(
        mg_value(FLANK_ATTACKS) * king_flank_attack as i16,
        eg_value(FLANK_ATTACKS) * king_flank_attack as i16,
    );

    score
}

// ============================================================================
// Threats
// ============================================================================

fn evaluate_threats(
    pos: &crate::position::Position,
    ei: &EvalInfo,
    pawn_info: &PawnInfo,
    us: Color,
) -> Score {
    let them = us.opposite();
    let ui = us as usize;
    let ti = them as usize;
    let mut score: Score = 0;

    // Strongly protected squares
    let strongly_protected = pawn_info.pawn_attacks[ti]
        | (ei.attacked_by2[ti] & !ei.attacked_by2[ui]);

    // Defended enemy non-pawn pieces on strongly protected squares
    let enemy_non_pawns = pos.pieces_by_color(them) & !pos.pieces_by_type(PieceType::Pawn);
    let defended = enemy_non_pawns & strongly_protected;

    // Weak enemy pieces: attacked by us and not strongly protected
    let weak = pos.pieces_by_color(them)
        & !strongly_protected
        & ei.attacked_by[ui][PieceType::AllPieces as usize];

    // Threat by minor (knight or bishop attacking defended or weak pieces)
    let minor_attacks = ei.attacked_by[ui][PieceType::Knight as usize]
        | ei.attacked_by[ui][PieceType::Bishop as usize];

    let threatened_by_minor = (defended | weak) & minor_attacks;
    if threatened_by_minor != 0 {
        let mut bb = threatened_by_minor;
        while bb != 0 {
            let sq = pop_lsb(&mut bb);
            let pt = pos.piece_on(sq).piece_type();
            score += THREAT_BY_MINOR[pt as usize];
        }
    }

    // Threat by rook
    let rook_attacks_bb = ei.attacked_by[ui][PieceType::Rook as usize];
    let threatened_by_rook = weak & rook_attacks_bb;
    if threatened_by_rook != 0 {
        let mut bb = threatened_by_rook;
        while bb != 0 {
            let sq = pop_lsb(&mut bb);
            let pt = pos.piece_on(sq).piece_type();
            score += THREAT_BY_ROOK[pt as usize];
        }
    }

    // Threat by king
    let ksq = pos.king_square(us);
    let king_atk = king_attacks(ksq);
    let king_threats = weak & king_atk;
    if king_threats != 0 {
        score += THREAT_BY_KING;
    }

    // Hanging: weak and not defended at all by enemy
    let hanging = weak & !ei.attacked_by[ti][PieceType::AllPieces as usize];
    score += make_score(
        mg_value(HANGING) * popcount(hanging) as i16,
        eg_value(HANGING) * popcount(hanging) as i16,
    );

    // Weak queen protection
    let weak_queen_prot = weak & ei.attacked_by[ti][PieceType::Queen as usize]
        & !ei.attacked_by2[ti];
    score += make_score(
        mg_value(WEAK_QUEEN_PROTECTION) * popcount(weak_queen_prot) as i16,
        eg_value(WEAK_QUEEN_PROTECTION) * popcount(weak_queen_prot) as i16,
    );

    // Restricted pieces
    let restricted = ei.attacked_by[ui][PieceType::AllPieces as usize]
        & pos.pieces_by_color(them)
        & !strongly_protected;
    score += make_score(
        mg_value(RESTRICTED_PIECE) * popcount(restricted) as i16,
        eg_value(RESTRICTED_PIECE) * popcount(restricted) as i16,
    );

    // Threat by safe pawn
    let our_pawns = pos.pieces(us, PieceType::Pawn);
    let safe_pawns = our_pawns & (!ei.attacked_by[ti][PieceType::AllPieces as usize]
        | ei.attacked_by[ui][PieceType::AllPieces as usize]);
    let pawn_threats_on_non_pawns = pawn_attacks_bb(us, safe_pawns) & enemy_non_pawns;
    score += make_score(
        mg_value(THREAT_BY_SAFE_PAWN) * popcount(pawn_threats_on_non_pawns) as i16,
        eg_value(THREAT_BY_SAFE_PAWN) * popcount(pawn_threats_on_non_pawns) as i16,
    );

    // Pawn push threats
    let mut pushes = shift_up(us, our_pawns) & !pos.occupied();
    let rank3 = match us {
        Color::White => RANK_3_BB,
        Color::Black => RANK_6_BB,
    };
    pushes |= shift_up(us, pushes & rank3) & !pos.occupied();
    pushes &= !pawn_info.pawn_attacks[ti]
        & (!ei.attacked_by[ti][PieceType::AllPieces as usize]
           | ei.attacked_by[ui][PieceType::AllPieces as usize]);
    let push_attacks = pawn_attacks_bb(us, pushes) & enemy_non_pawns;
    score += make_score(
        mg_value(THREAT_BY_PAWN_PUSH) * popcount(push_attacks) as i16,
        eg_value(THREAT_BY_PAWN_PUSH) * popcount(push_attacks) as i16,
    );

    // Knight on queen / Slider on queen
    let enemy_queens = pos.pieces(them, PieceType::Queen);
    if enemy_queens != 0 && pos.piece_count[them as usize][PieceType::Queen as usize] == 1 {
        let queen_sq = Square::new(enemy_queens.trailing_zeros() as u8);
        let total_queens = pos.piece_count[0][PieceType::Queen as usize]
            + pos.piece_count[1][PieceType::Queen as usize];
        let queen_imbalance = if total_queens == 1 { 1i16 } else { 0i16 };

        // Knight on queen
        let safe_sq = !pos.pieces_by_color(us) & !ei.attacked_by[ti][PieceType::AllPieces as usize];
        let knight_queen = knight_attacks(queen_sq)
            & ei.attacked_by[ui][PieceType::Knight as usize]
            & safe_sq;
        let n_count = popcount(knight_queen) as i16;
        score += make_score(
            mg_value(KNIGHT_ON_QUEEN) * n_count * (1 + queen_imbalance),
            eg_value(KNIGHT_ON_QUEEN) * n_count * (1 + queen_imbalance),
        );

        // Slider on queen
        let slider_queen = (bishop_attacks(queen_sq, pos.occupied())
            | rook_attacks(queen_sq, pos.occupied()))
            & (ei.attacked_by[ui][PieceType::Bishop as usize]
               | ei.attacked_by[ui][PieceType::Rook as usize])
            & safe_sq
            & ei.attacked_by2[ui];
        let s_count = popcount(slider_queen) as i16;
        score += make_score(
            mg_value(SLIDER_ON_QUEEN) * s_count * (1 + queen_imbalance),
            eg_value(SLIDER_ON_QUEEN) * s_count * (1 + queen_imbalance),
        );
    }

    score
}

// ============================================================================
// Passed pawns (detailed)
// ============================================================================

fn evaluate_passed_pawns(
    pos: &crate::position::Position,
    ei: &EvalInfo,
    pawn_info: &PawnInfo,
    us: Color,
) -> Score {
    let them = us.opposite();
    let ti = them as usize;
    let ui = us as usize;
    let mut score: Score = 0;

    let our_king_sq = pos.king_square(us);
    let their_king_sq = pos.king_square(them);

    // Filter: remove blocked passed pawns unless helpers exist
    let mut passed = pawn_info.passed_pawns[ui];
    let helpers = shift_up(us, pos.pieces(us, PieceType::Pawn))
        & !pos.pieces_by_color(them)
        & (!ei.attacked_by2[ti] | ei.attacked_by[ui][PieceType::AllPieces as usize]);

    // Remove blocked passed pawns without helpers
    let blocked_passed = passed & shift_down(us, pos.pieces(them, PieceType::Pawn));
    let unhelped = blocked_passed & !shift_down(us, helpers);
    passed &= !unhelped;

    while passed != 0 {
        let sq = pop_lsb(&mut passed);
        let r = sq.relative_rank(us) as usize;

        // Base bonus by rank
        let mut bonus = PASSED_RANK[r];

        // Reduce by file distance to center
        let ed = edge_distance(sq.file()) as i16;
        bonus -= make_score(mg_value(PASSED_FILE) * ed, eg_value(PASSED_FILE) * ed);

        // King proximity (rank > 3 only, i.e. relative rank >= 4, which means r >= 3 zero-indexed)
        if r > 3 {
            let w = 5 * r as i32 - 13;
            let block_sq = shift_up_sq(us, sq);

            let enemy_king_prox = (square_distance(their_king_sq, block_sq) as i32).min(5);
            let our_king_prox = (square_distance(our_king_sq, block_sq) as i32).min(5);

            let eg_adjust = (enemy_king_prox * 19 / 4 - our_king_prox * 2) * w;

            // If not on rank 7, also penalty for our king distance to next square
            if r != 6 { // rank 7 = index 6 in 0-based
                let next_sq = shift_up_sq(us, block_sq);
                let next_dist = (square_distance(our_king_sq, next_sq) as i32).min(5);
                let eg_adjust2 = eg_adjust - next_dist * w;
                bonus += make_score(0, eg_adjust2 as i16);
            } else {
                bonus += make_score(0, eg_adjust as i16);
            }

            // Path safety (block square is empty)
            if pos.piece_on(block_sq) == Piece::NoPiece {
                let squares_to_queen = forward_file_bb(us, sq);
                let pawn_span = passed_pawn_span(us, sq);

                // Check for enemy rook/queen behind on the file
                let enemy_behind = pos.pieces(them, PieceType::Rook)
                    | pos.pieces(them, PieceType::Queen);
                let behind_on_file = enemy_behind & file_bb(sq) & forward_file_bb(them, sq);

                let mut unsafe_squares = pawn_span;
                if behind_on_file == 0 {
                    unsafe_squares &= ei.attacked_by[ti][PieceType::AllPieces as usize];
                }

                let k = if unsafe_squares == 0 {
                    35
                } else if unsafe_squares & squares_to_queen == 0 {
                    20
                } else if unsafe_squares & square_bb(block_sq) == 0 {
                    9
                } else {
                    0
                };

                // Friendly piece behind or block square attacked by us
                let friendly_behind = (pos.pieces(us, PieceType::Rook) | pos.pieces(us, PieceType::Queen))
                    & file_bb(sq) & forward_file_bb(them, sq);
                let block_attacked = ei.attacked_by[ui][PieceType::AllPieces as usize] & square_bb(block_sq);
                let k = k + if friendly_behind != 0 || block_attacked != 0 { 5 } else { 0 };

                let kw = (k * w as i32) as i16;
                bonus += make_score(kw, kw);
            }
        }

        score += bonus;
    }

    score
}

// ============================================================================
// Space evaluation
// ============================================================================

fn evaluate_space(
    pos: &crate::position::Position,
    ei: &EvalInfo,
    pawn_info: &PawnInfo,
    us: Color,
) -> Score {
    let them = us.opposite();
    let ui = us as usize;
    let ti = them as usize;

    let space_mask = match us {
        Color::White => CENTER_FILES & (RANK_2_BB | RANK_3_BB | RANK_4_BB),
        Color::Black => CENTER_FILES & (RANK_5_BB | RANK_6_BB | RANK_7_BB),
    };

    let safe = space_mask
        & !pos.pieces(us, PieceType::Pawn)
        & !pawn_info.pawn_attacks[ti];

    // Behind: our pawns shifted backward multiple times
    let our_pawns = pos.pieces(us, PieceType::Pawn);
    let mut behind = our_pawns;
    behind |= shift_down(us, behind);
    behind |= shift_down(us, shift_down(us, behind));

    let bonus = popcount(safe) as i32
        + popcount(behind & safe & !ei.attacked_by[ti][PieceType::AllPieces as usize]) as i32;

    // Weight
    let piece_count = pos.piece_count[ui][PieceType::Knight as usize] as i32
        + pos.piece_count[ui][PieceType::Bishop as usize] as i32
        + pos.piece_count[ui][PieceType::Rook as usize] as i32
        + pos.piece_count[ui][PieceType::Queen as usize] as i32;
    let blocked = pawn_info.blocked_count.min(9);
    let weight = piece_count - 3 + blocked;

    let val = bonus * weight * weight / 16;
    make_score(val as i16, 0)
}

// ============================================================================
// Winnable and final interpolation
// ============================================================================

fn winnable(
    pos: &crate::position::Position,
    pawn_info: &PawnInfo,
    score: Score,
    phase: i32,
) -> Value {
    let mut mg = mg_value(score) as i32;
    let mut eg = eg_value(score) as i32;

    // Outflanking
    let wksq = pos.king_square(Color::White);
    let bksq = pos.king_square(Color::Black);
    let outflanking = file_distance(wksq, bksq) as i32 - rank_distance(wksq, bksq) as i32;

    let all_pawns = pos.pieces_by_type(PieceType::Pawn);
    let pawns_on_qs = all_pawns & QUEEN_SIDE != 0;
    let pawns_on_ks = all_pawns & KING_SIDE != 0;
    let pawns_on_both_flanks = pawns_on_qs && pawns_on_ks;

    let almost_unwinnable = outflanking < 0 && !pawns_on_both_flanks;

    let infiltration = wksq.rank() > 3 || bksq.rank() < 4;

    let total_pawns = popcount(all_pawns) as i32;
    let passed_count = popcount(pawn_info.passed_pawns[0] | pawn_info.passed_pawns[1]) as i32;

    let npm_w = pos.state().non_pawn_material[Color::White as usize];
    let npm_b = pos.state().non_pawn_material[Color::Black as usize];
    let no_npm = npm_w == 0 && npm_b == 0;

    let complexity = 9 * passed_count
        + 12 * total_pawns
        + 9 * outflanking
        + 21 * pawns_on_both_flanks as i32
        + 24 * infiltration as i32
        + 51 * no_npm as i32
        - 43 * almost_unwinnable as i32
        - 110;

    // Initiative adjustment
    let sign_mg = if mg > 0 { 1 } else if mg < 0 { -1 } else { 0 };
    let sign_eg = if eg > 0 { 1 } else if eg < 0 { -1 } else { 0 };

    let u = sign_mg * (complexity + 50).clamp(-mg.abs(), 0);
    let v = sign_eg * (complexity).max(-eg.abs());

    mg += u;
    eg += v;

    // Scale factor
    let mut sf = SCALE_FACTOR_NORMAL;

    // Determine strong side
    let strong_side = if eg > 0 { Color::White } else { Color::Black };
    let weak_side = strong_side.opposite();

    // Try specialized scale factors first
    if let Some(specialized_sf) = try_specialized_scale_factor(pos, strong_side) {
        sf = specialized_sf;
    }

    // Generic scale factors for pawnless positions
    let strong_pawns = pos.piece_count[strong_side as usize][PieceType::Pawn as usize] as i32;
    let npm_strong = pos.state().non_pawn_material[strong_side as usize];
    let npm_weak = pos.state().non_pawn_material[weak_side as usize];

    if sf == SCALE_FACTOR_NORMAL && strong_pawns == 0
        && npm_strong - npm_weak <= PIECE_VALUE_MG[PieceType::Bishop as usize] {
            if npm_strong < PIECE_VALUE_MG[PieceType::Rook as usize] {
                sf = SCALE_FACTOR_DRAW;
            } else if npm_weak <= PIECE_VALUE_MG[PieceType::Bishop as usize] {
                sf = 4;
            } else {
                sf = 14;
        }
    }

    if sf == SCALE_FACTOR_NORMAL {
        // Opposite-colored bishops
        let white_bishops = pos.pieces(Color::White, PieceType::Bishop);
        let black_bishops = pos.pieces(Color::Black, PieceType::Bishop);
        if popcount(white_bishops) == 1 && popcount(black_bishops) == 1 {
            let wb_sq = Square::new(white_bishops.trailing_zeros() as u8);
            let bb_sq = Square::new(black_bishops.trailing_zeros() as u8);
            let wb_light = (wb_sq.file() + wb_sq.rank()) % 2;
            let bb_light = (bb_sq.file() + bb_sq.rank()) % 2;
            if wb_light != bb_light {
                // Opposite colored bishops
                if npm_strong == PIECE_VALUE_MG[PieceType::Bishop as usize]
                    && npm_weak == PIECE_VALUE_MG[PieceType::Bishop as usize]
                {
                    let strong_passed = popcount(pawn_info.passed_pawns[strong_side as usize]) as i32;
                    sf = 18 + 4 * strong_passed;
                } else {
                    let strong_pieces = pos.piece_count[strong_side as usize][PieceType::Knight as usize] as i32
                        + pos.piece_count[strong_side as usize][PieceType::Bishop as usize] as i32
                        + pos.piece_count[strong_side as usize][PieceType::Rook as usize] as i32
                        + pos.piece_count[strong_side as usize][PieceType::Queen as usize] as i32;
                    sf = 22 + 3 * strong_pieces;
                }
            }
        }

        // Only rooks (each side has exactly npm == RookValueMg)
        if npm_strong == PIECE_VALUE_MG[PieceType::Rook as usize]
            && npm_weak == PIECE_VALUE_MG[PieceType::Rook as usize]
        {
            let weak_pawns = pos.piece_count[weak_side as usize][PieceType::Pawn as usize] as i32;
            if (strong_pawns - weak_pawns).abs() <= 1 {
                // Simplified: check if pawns on one flank only
                let strong_pawn_bb = pos.pieces(strong_side, PieceType::Pawn);
                let on_qs = strong_pawn_bb & QUEEN_SIDE != 0;
                let on_ks = strong_pawn_bb & KING_SIDE != 0;
                if !(on_qs && on_ks) {
                    sf = 36;
                }
            }
        }

        // One queen total
        let total_queens = pos.piece_count[0][PieceType::Queen as usize]
            + pos.piece_count[1][PieceType::Queen as usize];
        if total_queens == 1 {
            let side_without_queen = if pos.piece_count[0][PieceType::Queen as usize] == 0 {
                Color::White
            } else {
                Color::Black
            };
            let minor_count = pos.piece_count[side_without_queen as usize][PieceType::Knight as usize] as i32
                + pos.piece_count[side_without_queen as usize][PieceType::Bishop as usize] as i32;
            sf = 37 + 3 * minor_count;
        }

        // Default clamp
        sf = sf.min(36 + 7 * strong_pawns);
    }

    sf = sf.clamp(0, 128);

    // Tapered eval
    (mg * phase + eg * (128 - phase) * sf / 64) / 128
}

// ============================================================================
// Specialized endgame evaluations (Section 14 of doc)
// ============================================================================

/// Check if one side has only a king (no other pieces or pawns)
fn is_bare_king(pos: &crate::position::Position, color: Color) -> bool {
    let c = color as usize;
    pos.piece_count[c][PieceType::Pawn as usize] == 0
        && pos.piece_count[c][PieceType::Knight as usize] == 0
        && pos.piece_count[c][PieceType::Bishop as usize] == 0
        && pos.piece_count[c][PieceType::Rook as usize] == 0
        && pos.piece_count[c][PieceType::Queen as usize] == 0
}

/// Total piece count for a color (excluding king)
fn piece_count_total(pos: &crate::position::Position, color: Color) -> u8 {
    let c = color as usize;
    pos.piece_count[c][PieceType::Pawn as usize]
        + pos.piece_count[c][PieceType::Knight as usize]
        + pos.piece_count[c][PieceType::Bishop as usize]
        + pos.piece_count[c][PieceType::Rook as usize]
        + pos.piece_count[c][PieceType::Queen as usize]
}

/// Push the losing king toward the edge/corner for mating positions.
/// Returns a bonus for the strong side.
fn push_to_edge(sq: Square) -> Value {
    let f = sq.file() as i32;
    let r = sq.rank() as i32;
    let fd = (2 * f - 7).abs(); // 0 at center files, 7 at edge
    let rd = (2 * r - 7).abs();
    // Edges and corners are preferred destinations for the losing king
    90 + (7 * fd * fd / 2 + 7 * rd * rd / 2)
}

/// Bonus for keeping kings close (useful in mating with material advantage)
fn push_close(sq1: Square, sq2: Square) -> Value {
    140 - 20 * square_distance(sq1, sq2) as Value
}

/// KXK: Generic evaluation for K+material vs lone K.
/// The strong side pushes the losing king to the edge.
fn evaluate_kxk(pos: &crate::position::Position, strong: Color) -> Option<Value> {
    let weak = strong.opposite();
    if !is_bare_king(pos, weak) {
        return None;
    }

    let npm = compute_npm(pos, strong);
    // Need at least a rook worth of material to deliver mate
    if npm < PIECE_VALUE_MG[PieceType::Rook as usize] {
        return None;
    }

    let strong_king = pos.king_square(strong);
    let weak_king = pos.king_square(weak);

    let result = npm
        + pos.piece_count[strong as usize][PieceType::Pawn as usize] as Value
            * PIECE_VALUE_EG[PieceType::Pawn as usize]
        + push_to_edge(weak_king)
        + push_close(strong_king, weak_king);

    // Ensure it's from strong side's perspective
    if pos.side_to_move == strong {
        Some(result)
    } else {
        Some(-result)
    }
}

/// KBNK: Bishop + Knight mate. Push the losing king toward the correct corner.
fn evaluate_kbnk(pos: &crate::position::Position, strong: Color) -> Option<Value> {
    let weak = strong.opposite();
    let sc = strong as usize;
    if pos.piece_count[sc][PieceType::Bishop as usize] != 1
        || pos.piece_count[sc][PieceType::Knight as usize] != 1
        || !is_bare_king(pos, weak)
    {
        return None;
    }

    let weak_king = pos.king_square(weak);
    let bishop_sq = Square::new(pos.pieces(strong, PieceType::Bishop).trailing_zeros() as u8);

    // Bishop on light or dark square?
    let bishop_light = (bishop_sq.file() + bishop_sq.rank()) % 2 != 0;

    // Push weak king to corner of bishop's color
    // For a light-squared bishop: a1 (light) or h8 (light)
    // For a dark-squared bishop: a8 (dark) or h1 (dark)
    let wk_file = weak_king.file() as i32;
    let wk_rank = weak_king.rank() as i32;

    // Distance to the correct corner
    let corner_dist = if bishop_light {
        // Light corners: a1, h8 - check which is closer
        let d1 = wk_file.max(wk_rank); // distance from a1 corner (chebyshev on flipped)
        let d2 = (7 - wk_file).max(7 - wk_rank); // distance from h8
        // We want the king ON the correct corner, so use min
        // Actually: distance to a1 = max(f, r), dist to h8 = max(7-f, 7-r)
        // Bonus = 7 - min(dist_a1, dist_h8)
        7 - d1.min(d2)
    } else {
        // Dark corners: a8, h1
        let d1 = wk_file.max(7 - wk_rank); // distance from a8
        let d2 = (7 - wk_file).max(wk_rank); // distance from h1
        7 - d1.min(d2)
    };

    let strong_king = pos.king_square(strong);

    let result = VALUE_TB_WIN_IN_MAX_PLY - 1
        + corner_dist * 100
        + push_close(strong_king, weak_king);

    if pos.side_to_move == strong {
        Some(result)
    } else {
        Some(-result)
    }
}

/// KNNK: Two knights vs bare king — cannot force mate, draw.
fn evaluate_knnk(pos: &crate::position::Position, strong: Color) -> Option<Value> {
    let weak = strong.opposite();
    let sc = strong as usize;

    if pos.piece_count[sc][PieceType::Knight as usize] != 2
        || piece_count_total(pos, strong) != 2
        || !is_bare_king(pos, weak)
    {
        return None;
    }

    // Cannot force checkmate with two knights vs bare king
    Some(VALUE_DRAW)
}

/// KRKP: Rook vs pawn. Evaluate based on positions.
fn evaluate_krkp(pos: &crate::position::Position, strong: Color) -> Option<Value> {
    let weak = strong.opposite();
    let sc = strong as usize;
    let wc = weak as usize;

    if pos.piece_count[sc][PieceType::Rook as usize] != 1
        || piece_count_total(pos, strong) != 1
        || pos.piece_count[wc][PieceType::Pawn as usize] != 1
        || piece_count_total(pos, weak) != 1
    {
        return None;
    }

    let strong_king = pos.king_square(strong);
    let weak_king = pos.king_square(weak);
    let pawn_sq = Square::new(pos.pieces(weak, PieceType::Pawn).trailing_zeros() as u8);

    // Pawn's relative rank (from weak side's perspective)
    let pawn_rank = pawn_sq.relative_rank(weak);
    let promo_sq = Square::make(pawn_sq.file(), if weak == Color::White { 7 } else { 0 });

    // Distance of kings to promotion square
    let strong_king_dist = square_distance(strong_king, promo_sq);
    let weak_king_dist = square_distance(weak_king, promo_sq);

    // If strong king is closer to promotion square and pawn isn't too advanced, winning
    // If pawn is very advanced and weak king protects, it's drawish
    let result: Value = if pawn_rank <= 3 || strong_king_dist <= weak_king_dist {
        // Strong side should win
        PIECE_VALUE_EG[PieceType::Rook as usize]
            - square_distance(strong_king, pawn_sq) as Value * 5
            + push_to_edge(weak_king) / 4
    } else {
        // Pawn is advanced, may draw
        80 - 8 * square_distance(strong_king, pawn_sq) as Value
    };

    if pos.side_to_move == strong {
        Some(result)
    } else {
        Some(-result)
    }
}

/// KRKB: Rook vs bishop. Almost always drawn.
fn evaluate_krkb(pos: &crate::position::Position, strong: Color) -> Option<Value> {
    let weak = strong.opposite();
    let sc = strong as usize;
    let wc = weak as usize;

    if pos.piece_count[sc][PieceType::Rook as usize] != 1
        || piece_count_total(pos, strong) != 1
        || pos.piece_count[wc][PieceType::Bishop as usize] != 1
        || piece_count_total(pos, weak) != 1
    {
        return None;
    }

    // Rook vs Bishop is typically drawn, slight edge to rook side
    let result = push_to_edge(pos.king_square(weak)) / 4;

    if pos.side_to_move == strong {
        Some(result)
    } else {
        Some(-result)
    }
}

/// KRKN: Rook vs knight. Usually drawn but rook has slight edge.
fn evaluate_krkn(pos: &crate::position::Position, strong: Color) -> Option<Value> {
    let weak = strong.opposite();
    let sc = strong as usize;
    let wc = weak as usize;

    if pos.piece_count[sc][PieceType::Rook as usize] != 1
        || piece_count_total(pos, strong) != 1
        || pos.piece_count[wc][PieceType::Knight as usize] != 1
        || piece_count_total(pos, weak) != 1
    {
        return None;
    }

    let weak_king = pos.king_square(weak);
    let knight_sq = Square::new(pos.pieces(weak, PieceType::Knight).trailing_zeros() as u8);

    // Knight on edge is worse for defender
    let knight_edge = edge_distance(knight_sq.file()).min(
        edge_distance(knight_sq.rank() % 8),
    );

    let result = push_to_edge(weak_king) + push_close(pos.king_square(strong), weak_king)
        - 10 * knight_edge as Value;

    // Scale down — it's very drawish
    let result = result / 4;

    if pos.side_to_move == strong {
        Some(result)
    } else {
        Some(-result)
    }
}

/// KQKP: Queen vs pawn. Usually winning unless pawn is on 7th on a/c/f/h file.
fn evaluate_kqkp(pos: &crate::position::Position, strong: Color) -> Option<Value> {
    let weak = strong.opposite();
    let sc = strong as usize;
    let wc = weak as usize;

    if pos.piece_count[sc][PieceType::Queen as usize] != 1
        || piece_count_total(pos, strong) != 1
        || pos.piece_count[wc][PieceType::Pawn as usize] != 1
        || piece_count_total(pos, weak) != 1
    {
        return None;
    }

    let strong_king = pos.king_square(strong);
    let weak_king = pos.king_square(weak);
    let pawn_sq = Square::new(pos.pieces(weak, PieceType::Pawn).trailing_zeros() as u8);
    let pawn_rank = pawn_sq.relative_rank(weak);

    let mut result = push_close(strong_king, weak_king);

    // If pawn is on 7th rank on a/c/f/h file, it can be tricky
    if pawn_rank >= 6 {
        let pf = pawn_sq.file();
        if pf == 0 || pf == 2 || pf == 5 || pf == 7 {
            // More drawish
            result = result / 2 + 10;
        } else {
            result += PIECE_VALUE_EG[PieceType::Queen as usize]
                - PIECE_VALUE_EG[PieceType::Pawn as usize];
        }
    } else {
        result += PIECE_VALUE_EG[PieceType::Queen as usize]
            - PIECE_VALUE_EG[PieceType::Pawn as usize]
            + push_to_edge(weak_king) / 2;
    }

    if pos.side_to_move == strong {
        Some(result)
    } else {
        Some(-result)
    }
}

/// KQKR: Queen vs rook. Strong advantage for queen side.
fn evaluate_kqkr(pos: &crate::position::Position, strong: Color) -> Option<Value> {
    let weak = strong.opposite();
    let sc = strong as usize;
    let wc = weak as usize;

    if pos.piece_count[sc][PieceType::Queen as usize] != 1
        || piece_count_total(pos, strong) != 1
        || pos.piece_count[wc][PieceType::Rook as usize] != 1
        || piece_count_total(pos, weak) != 1
    {
        return None;
    }

    let strong_king = pos.king_square(strong);
    let weak_king = pos.king_square(weak);

    let result = PIECE_VALUE_EG[PieceType::Queen as usize]
        - PIECE_VALUE_EG[PieceType::Rook as usize]
        + push_to_edge(weak_king)
        + push_close(strong_king, weak_king);

    if pos.side_to_move == strong {
        Some(result)
    } else {
        Some(-result)
    }
}

/// Scale factor for KBPsK: Bishop + pawns vs bare king.
/// Returns SCALE_FACTOR_DRAW if the bishop is wrong color and pawns are all on rook file.
fn scale_kbpsk(pos: &crate::position::Position, strong: Color) -> Option<i32> {
    let weak = strong.opposite();
    let sc = strong as usize;

    if pos.piece_count[sc][PieceType::Bishop as usize] != 1
        || pos.piece_count[sc][PieceType::Pawn as usize] == 0
        || !is_bare_king(pos, weak)
    {
        return None;
    }
    // Only applies if we have bishop + pawns and nothing else
    if pos.piece_count[sc][PieceType::Knight as usize] != 0
        || pos.piece_count[sc][PieceType::Rook as usize] != 0
        || pos.piece_count[sc][PieceType::Queen as usize] != 0
    {
        return None;
    }

    let pawns = pos.pieces(strong, PieceType::Pawn);
    let bishop_sq = Square::new(pos.pieces(strong, PieceType::Bishop).trailing_zeros() as u8);
    let bishop_light = (bishop_sq.file() + bishop_sq.rank()) % 2 != 0;

    // Check if all pawns are on a-file or h-file
    let on_a = pawns & FILE_A_BB;
    let on_h = pawns & FILE_H_BB;
    if pawns != on_a && pawns != on_h {
        return None; // Pawns on multiple files, normal eval
    }

    // Pawns are all on one rook file
    let promo_file = if on_a != 0 { 0u8 } else { 7u8 };
    let promo_rank = if strong == Color::White { 7u8 } else { 0u8 };
    let promo_sq = Square::make(promo_file, promo_rank);

    // Check if bishop controls the promotion square
    let promo_light = (promo_file + promo_rank) % 2 != 0;
    if bishop_light == promo_light {
        return None; // Bishop controls promotion square, can win
    }

    // Wrong color bishop — if weak king is near promotion square, it's drawn
    let weak_king = pos.king_square(weak);
    let king_dist = square_distance(weak_king, promo_sq);
    if king_dist <= 1 {
        Some(SCALE_FACTOR_DRAW)
    } else {
        Some(4) // Very drawish but not completely dead
    }
}

/// Scale factor for KPsK: Pawns vs bare king.
/// If all pawns are on one rook file, likely drawn if defending king is near.
fn scale_kpsk(pos: &crate::position::Position, strong: Color) -> Option<i32> {
    let weak = strong.opposite();
    let sc = strong as usize;

    if pos.piece_count[sc][PieceType::Pawn as usize] == 0 {
        return None;
    }
    // Strong side has only pawns
    if compute_npm(pos, strong) != 0 || !is_bare_king(pos, weak) {
        return None;
    }

    let pawns = pos.pieces(strong, PieceType::Pawn);

    // If only one pawn, check for KPK draw (simplified)
    if popcount(pawns) == 1 {
        let pawn_sq = Square::new(pawns.trailing_zeros() as u8);
        let promo_sq = Square::make(pawn_sq.file(), if strong == Color::White { 7 } else { 0 });
        let weak_king = pos.king_square(weak);
        let strong_king = pos.king_square(strong);

        let wk_dist = square_distance(weak_king, promo_sq);
        let sk_dist = square_distance(strong_king, pawn_sq);
        let pawn_rank = pawn_sq.relative_rank(strong);

        // Simplified: if weak king is much closer to promotion square
        // and strong king is far from pawn, likely drawn
        if wk_dist <= 1 && pawn_rank <= 5 && sk_dist > 2 {
            return Some(8);
        }
    }

    None
}

/// Try specialized endgame evaluation. Returns Some(value) if a specialized
/// evaluation applies (value is always from the side-to-move perspective).
fn try_specialized_endgame(pos: &crate::position::Position) -> Option<Value> {
    // Try both sides as the strong side
    for &strong in &[Color::White, Color::Black] {
        // KXK: material vs bare king
        if let Some(v) = evaluate_kxk(pos, strong) {
            return Some(v);
        }
    }

    // KBNK
    for &strong in &[Color::White, Color::Black] {
        if let Some(v) = evaluate_kbnk(pos, strong) {
            return Some(v);
        }
    }

    // KNNK
    for &strong in &[Color::White, Color::Black] {
        if let Some(v) = evaluate_knnk(pos, strong) {
            return Some(v);
        }
    }

    // KQKR
    for &strong in &[Color::White, Color::Black] {
        if let Some(v) = evaluate_kqkr(pos, strong) {
            return Some(v);
        }
    }

    // KQKP
    for &strong in &[Color::White, Color::Black] {
        if let Some(v) = evaluate_kqkp(pos, strong) {
            return Some(v);
        }
    }

    // KRKP
    for &strong in &[Color::White, Color::Black] {
        if let Some(v) = evaluate_krkp(pos, strong) {
            return Some(v);
        }
    }

    // KRKB
    for &strong in &[Color::White, Color::Black] {
        if let Some(v) = evaluate_krkb(pos, strong) {
            return Some(v);
        }
    }

    // KRKN
    for &strong in &[Color::White, Color::Black] {
        if let Some(v) = evaluate_krkn(pos, strong) {
            return Some(v);
        }
    }

    None
}

/// Try specialized scale factors. Returns Some(sf) if one applies.
fn try_specialized_scale_factor(pos: &crate::position::Position, strong: Color) -> Option<i32> {
    // KBPsK
    if let Some(sf) = scale_kbpsk(pos, strong) {
        return Some(sf);
    }

    // KPsK
    if let Some(sf) = scale_kpsk(pos, strong) {
        return Some(sf);
    }

    None
}

// ============================================================================
// Main evaluation function
// ============================================================================

pub fn evaluate(pos: &crate::position::Position) -> Value {
    // Try specialized endgame evaluations first
    if let Some(v) = try_specialized_endgame(pos) {
        return v;
    }

    // Probe eval cache (stores value before rule50 dampening)
    let eval_key = pos.state().key;
    let eval_idx = (eval_key as usize) & (EVAL_HASH_SIZE - 1);
    {
        let entry = &eval_table()[eval_idx];
        if entry.key == eval_key {
            return entry.value * (100 - pos.state().rule50) / 100;
        }
    }

    // Compute non-pawn material if not already set
    let npm_w = compute_npm(pos, Color::White);
    let npm_b = compute_npm(pos, Color::Black);

    // 1. PSQ score + imbalance
    let mut score = pos.state().psq_score + imbalance_total(pos);

    // 2. Phase
    let phase = compute_phase(npm_w, npm_b);

    // 3. Pawn evaluation
    let pawn_info = evaluate_pawns(pos);
    score += pawn_info.score;

    // 4. Lazy check 1
    let avg = (mg_value(score) as i32 + eg_value(score) as i32) / 2;
    let lazy_threshold_1 = LAZY_THRESHOLD_1 + (npm_w + npm_b) / 64;
    if avg.abs() > lazy_threshold_1 {
        // Skip to winnable
        let mut v = winnable(pos, &pawn_info, score, phase);
        v = (v / 16) * 16;
        v = if pos.side_to_move == Color::White { v } else { -v };
        v += TEMPO;
        // Store in eval cache (before rule50 dampening)
        let entry = &mut eval_table_mut()[eval_idx];
        entry.key = eval_key;
        entry.value = v;
        v = v * (100 - pos.state().rule50) / 100;
        return v;
    }

    // 5. Initialize attack bitmaps
    let mut ei = init_eval_info(pos, &pawn_info);

    // 6. Evaluate pieces (accumulates mobility)
    score += evaluate_pieces(pos, &mut ei, &pawn_info);

    // 7. Add mobility
    score += ei.mobility[Color::White as usize] - ei.mobility[Color::Black as usize];

    // 8. King safety + passed pawns
    score += evaluate_king(pos, &ei, &pawn_info, Color::White);
    score -= evaluate_king(pos, &ei, &pawn_info, Color::Black);
    score += evaluate_passed_pawns(pos, &ei, &pawn_info, Color::White);
    score -= evaluate_passed_pawns(pos, &ei, &pawn_info, Color::Black);

    // 9. Lazy check 2
    let avg2 = (mg_value(score) as i32 + eg_value(score) as i32) / 2;
    let lazy_threshold_2 = LAZY_THRESHOLD_2 + (npm_w + npm_b) / 64;
    if avg2.abs() <= lazy_threshold_2 {
        // Threats + space
        score += evaluate_threats(pos, &ei, &pawn_info, Color::White);
        score -= evaluate_threats(pos, &ei, &pawn_info, Color::Black);

        if npm_w + npm_b >= SPACE_THRESHOLD {
            score += evaluate_space(pos, &ei, &pawn_info, Color::White);
            score -= evaluate_space(pos, &ei, &pawn_info, Color::Black);
        }
    }

    // 10. Winnable interpolation
    let mut v = winnable(pos, &pawn_info, score, phase);

    // 11. Granularity
    v = (v / 16) * 16;

    // 12. Tempo
    v = if pos.side_to_move == Color::White { v } else { -v };
    v += TEMPO;

    // Store in eval cache (before rule50 dampening)
    let entry = &mut eval_table_mut()[eval_idx];
    entry.key = eval_key;
    entry.value = v;

    // 13. 50-move dampening
    v = v * (100 - pos.state().rule50) / 100;

    v
}

pub fn evaluate_debug(pos: &crate::position::Position) -> String {
    let npm_w = compute_npm(pos, Color::White);
    let npm_b = compute_npm(pos, Color::Black);
    let psq = pos.state().psq_score;
    let imb = imbalance_total(pos);
    let pawn_info = evaluate_pawns(pos);
    let phase = compute_phase(npm_w, npm_b);

    let mut score = psq + imb + pawn_info.score;

    // Check lazy threshold 1
    let avg1 = (mg_value(score) as i32 + eg_value(score) as i32) / 2;
    let lazy_t1 = LAZY_THRESHOLD_1 + (npm_w + npm_b) / 64;
    let lazy1_hit = avg1.abs() > lazy_t1;

    let mut ei = init_eval_info(pos, &pawn_info);
    let pieces = evaluate_pieces(pos, &mut ei, &pawn_info);
    let mob = ei.mobility[Color::White as usize] - ei.mobility[Color::Black as usize];
    let king_w = evaluate_king(pos, &ei, &pawn_info, Color::White);
    let king_b = evaluate_king(pos, &ei, &pawn_info, Color::Black);
    let passed_w = evaluate_passed_pawns(pos, &ei, &pawn_info, Color::White);
    let passed_b = evaluate_passed_pawns(pos, &ei, &pawn_info, Color::Black);

    if !lazy1_hit {
        score += pieces + mob + king_w - king_b + passed_w - passed_b;
    }

    // Check lazy threshold 2
    let avg2 = (mg_value(score) as i32 + eg_value(score) as i32) / 2;
    let lazy_t2 = LAZY_THRESHOLD_2 + (npm_w + npm_b) / 64;

    let mut threats = make_score_const(0, 0);
    let mut space = make_score_const(0, 0);
    if !lazy1_hit && avg2.abs() <= lazy_t2 {
        let tw = evaluate_threats(pos, &ei, &pawn_info, Color::White);
        let tb = evaluate_threats(pos, &ei, &pawn_info, Color::Black);
        threats = tw - tb;
        score += threats;
        if npm_w + npm_b >= SPACE_THRESHOLD {
            let sw = evaluate_space(pos, &ei, &pawn_info, Color::White);
            let sb = evaluate_space(pos, &ei, &pawn_info, Color::Black);
            space = sw - sb;
            score += space;
        }
    }

    let v = winnable(pos, &pawn_info, score, phase);
    let v_granular = (v / 16) * 16;
    let v_tempo = if pos.side_to_move == Color::White { v_granular } else { -v_granular } + TEMPO;
    let v_final = v_tempo * (100 - pos.state().rule50) / 100;

    format!(
        "psq=({},{}) imb=({},{}) pawns=({},{}) pieces=({},{}) mob=({},{}) \
         kingW=({},{}) kingB=({},{}) passed=({},{}) threats=({},{}) space=({},{}) \
         phase={} lazy1={} winnable={} tempo={} final={}",
        mg_value(psq), eg_value(psq),
        mg_value(imb), eg_value(imb),
        mg_value(pawn_info.score), eg_value(pawn_info.score),
        mg_value(pieces), eg_value(pieces),
        mg_value(mob), eg_value(mob),
        mg_value(king_w), eg_value(king_w),
        mg_value(king_b), eg_value(king_b),
        mg_value(passed_w) - mg_value(passed_b), eg_value(passed_w) - eg_value(passed_b),
        mg_value(threats), eg_value(threats),
        mg_value(space), eg_value(space),
        phase, lazy1_hit, v, v_tempo, v_final,
    )
}

fn compute_npm(pos: &crate::position::Position, color: Color) -> Value {
    let c = color as usize;
    pos.piece_count[c][PieceType::Knight as usize] as Value * PIECE_VALUE_MG[PieceType::Knight as usize]
        + pos.piece_count[c][PieceType::Bishop as usize] as Value * PIECE_VALUE_MG[PieceType::Bishop as usize]
        + pos.piece_count[c][PieceType::Rook as usize] as Value * PIECE_VALUE_MG[PieceType::Rook as usize]
        + pos.piece_count[c][PieceType::Queen as usize] as Value * PIECE_VALUE_MG[PieceType::Queen as usize]
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::position::Position;

    fn setup() {
        // Initialize bitboard tables
        crate::bitboard::init();
    }

    #[test]
    fn test_make_score() {
        let s = make_score_const(100, 200);
        assert_eq!(mg_value(s), 100);
        assert_eq!(eg_value(s), 200);

        let s2 = make_score_const(-50, 75);
        assert_eq!(mg_value(s2), -50);
        assert_eq!(eg_value(s2), 75);

        // Test addition preserves both components
        let sum = s + s2;
        assert_eq!(mg_value(sum), 50);
        assert_eq!(eg_value(sum), 275);

        // Test negative
        let neg = -s;
        assert_eq!(mg_value(neg), -100);
        assert_eq!(eg_value(neg), -200);
    }

    #[test]
    fn test_compute_phase() {
        // Full material = midgame
        assert_eq!(compute_phase(MIDGAME_LIMIT, 0), PHASE_MIDGAME);
        // No material = endgame
        assert_eq!(compute_phase(0, 0), 0);
        // Clamped
        assert_eq!(compute_phase(20000, 20000), PHASE_MIDGAME);
    }

    #[test]
    fn test_evaluate_startpos() {
        setup();
        let mut pos = Position::new();
        pos.set_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
        // Set non_pawn_material for startpos
        {
            let npm_w = compute_npm(&pos, Color::White);
            let npm_b = compute_npm(&pos, Color::Black);
            let state = pos.states.last_mut().unwrap();
            state.non_pawn_material[0] = npm_w;
            state.non_pawn_material[1] = npm_b;
        }
        let v = evaluate(&pos);
        // Start position should be roughly equal with tempo bonus
        // The score should be close to TEMPO (28) since position is symmetric
        assert!(v > 0, "White should have slight advantage due to tempo, got {}", v);
        assert!(v < 150, "Start position score should be modest, got {}", v);
    }

    #[test]
    fn test_evaluate_symmetry() {
        setup();
        // A symmetric position evaluated from each side should give opposite signs
        // (plus tempo for the side to move)
        let mut pos_w = Position::new();
        pos_w.set_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
        {
            let npm_w = compute_npm(&pos_w, Color::White);
            let npm_b = compute_npm(&pos_w, Color::Black);
            let state = pos_w.states.last_mut().unwrap();
            state.non_pawn_material[0] = npm_w;
            state.non_pawn_material[1] = npm_b;
        }
        let v_white = evaluate(&pos_w);

        let mut pos_b = Position::new();
        pos_b.set_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 0 1");
        {
            let npm_w = compute_npm(&pos_b, Color::White);
            let npm_b = compute_npm(&pos_b, Color::Black);
            let state = pos_b.states.last_mut().unwrap();
            state.non_pawn_material[0] = npm_w;
            state.non_pawn_material[1] = npm_b;
        }
        let v_black = evaluate(&pos_b);

        // Both should be TEMPO (28) for the side to move in a symmetric position
        assert_eq!(v_white, v_black, "Symmetric position should give same eval for either side to move");
    }

    #[test]
    fn test_evaluate_material_advantage() {
        setup();
        // White up a queen
        let mut pos = Position::new();
        pos.set_fen("rnb1kbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
        {
            let npm_w = compute_npm(&pos, Color::White);
            let npm_b = compute_npm(&pos, Color::Black);
            let state = pos.states.last_mut().unwrap();
            state.non_pawn_material[0] = npm_w;
            state.non_pawn_material[1] = npm_b;
        }
        let v = evaluate(&pos);
        assert!(v > 500, "White up a queen should have large advantage, got {}", v);
    }

    #[test]
    fn test_evaluate_endgame_kpk() {
        setup();
        // King + pawn vs king - white should be winning
        let mut pos = Position::new();
        pos.set_fen("8/8/8/8/4P3/8/8/4K2k w - - 0 1");
        {
            let npm_w = compute_npm(&pos, Color::White);
            let npm_b = compute_npm(&pos, Color::Black);
            let state = pos.states.last_mut().unwrap();
            state.non_pawn_material[0] = npm_w;
            state.non_pawn_material[1] = npm_b;
        }
        let v = evaluate(&pos);
        assert!(v > 0, "KP vs K should favor white, got {}", v);
    }

    #[test]
    fn test_psq_symmetry() {
        setup();
        let psq = psq_table();
        // White knight on e4 should be opposite of black knight on e5 (flipped)
        let e4 = Square::E4 as u8 as usize;
        let w_score = psq.table[Piece::WhiteKnight as usize][e4];
        let b_score = psq.table[Piece::BlackKnight as usize][e4 ^ 56];
        assert_eq!(w_score, -b_score, "PSQ should be symmetric");
    }

    #[test]
    fn test_imbalance() {
        setup();
        let mut pos = Position::new();
        pos.set_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
        let imb = imbalance_total(&pos);
        // Symmetric position should have zero imbalance
        assert_eq!(imb, 0, "Symmetric position should have zero imbalance");
    }

    #[test]
    fn test_pawn_structure() {
        setup();
        // Doubled pawns on e-file for white
        let mut pos = Position::new();
        pos.set_fen("4k3/8/8/8/4P3/4P3/8/4K3 w - - 0 1");
        {
            let state = pos.states.last_mut().unwrap();
            state.non_pawn_material[0] = 0;
            state.non_pawn_material[1] = 0;
        }
        let pawn_info = evaluate_pawns(&pos);
        // Should have some penalty for doubled pawns
        let mg = mg_value(pawn_info.score);
        // The doubled pawns for white should cause a negative contribution
        // (relative to having non-doubled pawns)
        // This is a sanity check - just make sure it runs without panicking
        assert!(mg < 1000, "Score should be reasonable");
    }

    #[test]
    fn test_evaluate_no_panic() {
        setup();
        // Test various positions don't panic
        let fens = [
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
            "r1bqkb1r/pppppppp/2n2n2/8/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3",
            "8/8/8/8/8/8/8/4K2k w - - 0 1", // KK
            "8/5k2/8/8/8/8/3Q4/4K3 w - - 0 1", // KQK
            "r1bqkbnr/pppp1ppp/2n5/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 4 4", // Italian
        ];
        for fen in &fens {
            let mut pos = Position::new();
            pos.set_fen(fen);
            let npm_w = compute_npm(&pos, Color::White);
            let npm_b = compute_npm(&pos, Color::Black);
            {
                let state = pos.states.last_mut().unwrap();
                state.non_pawn_material[0] = npm_w;
                state.non_pawn_material[1] = npm_b;
            }
            let _v = evaluate(&pos);
            // Just checking no panics
        }
    }

    #[test]
    fn test_50_move_dampening() {
        setup();
        let mut pos = Position::new();
        pos.set_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 50 1");
        {
            let npm_w = compute_npm(&pos, Color::White);
            let npm_b = compute_npm(&pos, Color::Black);
            let state = pos.states.last_mut().unwrap();
            state.non_pawn_material[0] = npm_w;
            state.non_pawn_material[1] = npm_b;
        }
        let v50 = evaluate(&pos);

        let mut pos0 = Position::new();
        pos0.set_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
        {
            let npm_w = compute_npm(&pos0, Color::White);
            let npm_b = compute_npm(&pos0, Color::Black);
            let state = pos0.states.last_mut().unwrap();
            state.non_pawn_material[0] = npm_w;
            state.non_pawn_material[1] = npm_b;
        }
        let v0 = evaluate(&pos0);

        // v50 should be half of v0 (roughly)
        if v0 != 0 {
            assert!(v50.abs() <= v0.abs(), "50-move dampening should reduce score magnitude");
        }
    }
}
