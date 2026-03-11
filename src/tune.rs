// Texel Tuning Infrastructure
//
// Trace-based approach: run the real evaluate() logic, but record coefficients
// for each parameter so that eval = sum(coeff[i] * param[i]).
// This allows efficient gradient-free optimization (coordinate descent).

// Note: bitboard/position/types are used by the tuner binary (src/bin/tune.rs),
// which uses the types defined here. The EvalParams struct itself only needs
// standard library types.

// ============================================================================
// Parameter indices - defines the layout of the flat parameter vector
// ============================================================================

// Each "Score" parameter occupies 2 slots: [mg, eg]
// Single-value parameters occupy 1 slot.

// Piece values: 5 pieces x 2 (mg/eg) = 10
// Index 0..10
pub const IDX_PIECE_VALUES: usize = 0;
pub const NUM_PIECE_VALUES: usize = 10; // pawn_mg, pawn_eg, knight_mg, ..., queen_eg

// PSQT: knight 32x2, bishop 32x2, rook 32x2, queen 32x2, king 32x2, pawn 48x2
// = (5*32 + 48) * 2 = 416
pub const IDX_KNIGHT_PSQT: usize = IDX_PIECE_VALUES + NUM_PIECE_VALUES; // 10
pub const NUM_KNIGHT_PSQT: usize = 64; // 32 mg + 32 eg

pub const IDX_BISHOP_PSQT: usize = IDX_KNIGHT_PSQT + NUM_KNIGHT_PSQT; // 74
pub const NUM_BISHOP_PSQT: usize = 64;

pub const IDX_ROOK_PSQT: usize = IDX_BISHOP_PSQT + NUM_BISHOP_PSQT; // 138
pub const NUM_ROOK_PSQT: usize = 64;

pub const IDX_QUEEN_PSQT: usize = IDX_ROOK_PSQT + NUM_ROOK_PSQT; // 202
pub const NUM_QUEEN_PSQT: usize = 64;

pub const IDX_KING_PSQT: usize = IDX_QUEEN_PSQT + NUM_QUEEN_PSQT; // 266
pub const NUM_KING_PSQT: usize = 64;

pub const IDX_PAWN_PSQT: usize = IDX_KING_PSQT + NUM_KING_PSQT; // 330
pub const NUM_PAWN_PSQT: usize = 96; // 48 mg + 48 eg (ranks 1-6, 8 files)

// Mobility: knight 9x2, bishop 14x2, rook 15x2, queen 28x2 = 132
pub const IDX_MOBILITY_KNIGHT: usize = IDX_PAWN_PSQT + NUM_PAWN_PSQT; // 426
pub const NUM_MOBILITY_KNIGHT: usize = 18;

pub const IDX_MOBILITY_BISHOP: usize = IDX_MOBILITY_KNIGHT + NUM_MOBILITY_KNIGHT; // 444
pub const NUM_MOBILITY_BISHOP: usize = 28;

pub const IDX_MOBILITY_ROOK: usize = IDX_MOBILITY_BISHOP + NUM_MOBILITY_BISHOP; // 472
pub const NUM_MOBILITY_ROOK: usize = 30;

pub const IDX_MOBILITY_QUEEN: usize = IDX_MOBILITY_ROOK + NUM_MOBILITY_ROOK; // 502
pub const NUM_MOBILITY_QUEEN: usize = 56;

// Pawn structure: connected[8] (mg only), isolated mg/eg, backward mg/eg,
// doubled mg/eg, weak_lever mg/eg, weak_unopposed mg/eg, blocked_pawn[2] mg/eg
pub const IDX_CONNECTED: usize = IDX_MOBILITY_QUEEN + NUM_MOBILITY_QUEEN; // 558
pub const NUM_CONNECTED: usize = 8; // single values (mg-only, eg derived from rank)

pub const IDX_ISOLATED: usize = IDX_CONNECTED + NUM_CONNECTED; // 566
pub const NUM_ISOLATED: usize = 2; // mg, eg

pub const IDX_BACKWARD: usize = IDX_ISOLATED + NUM_ISOLATED; // 568
pub const NUM_BACKWARD: usize = 2;

pub const IDX_DOUBLED: usize = IDX_BACKWARD + NUM_BACKWARD; // 570
pub const NUM_DOUBLED: usize = 2;

pub const IDX_WEAK_LEVER: usize = IDX_DOUBLED + NUM_DOUBLED; // 572
pub const NUM_WEAK_LEVER: usize = 2;

pub const IDX_WEAK_UNOPPOSED: usize = IDX_WEAK_LEVER + NUM_WEAK_LEVER; // 574
pub const NUM_WEAK_UNOPPOSED: usize = 2;

pub const IDX_BLOCKED_PAWN: usize = IDX_WEAK_UNOPPOSED + NUM_WEAK_UNOPPOSED; // 576
pub const NUM_BLOCKED_PAWN: usize = 4; // [0] mg/eg, [1] mg/eg

// Passed pawns: passed_rank[8] mg/eg, passed_file mg/eg = 18
pub const IDX_PASSED_RANK: usize = IDX_BLOCKED_PAWN + NUM_BLOCKED_PAWN; // 580
pub const NUM_PASSED_RANK: usize = 16; // 8 mg + 8 eg

pub const IDX_PASSED_FILE: usize = IDX_PASSED_RANK + NUM_PASSED_RANK; // 596
pub const NUM_PASSED_FILE: usize = 2;

// Threats
pub const IDX_THREAT_BY_MINOR: usize = IDX_PASSED_FILE + NUM_PASSED_FILE; // 598
pub const NUM_THREAT_BY_MINOR: usize = 14; // 7 mg + 7 eg

pub const IDX_THREAT_BY_ROOK: usize = IDX_THREAT_BY_MINOR + NUM_THREAT_BY_MINOR; // 612
pub const NUM_THREAT_BY_ROOK: usize = 14;

pub const IDX_THREAT_BY_KING: usize = IDX_THREAT_BY_ROOK + NUM_THREAT_BY_ROOK; // 626
pub const NUM_THREAT_BY_KING: usize = 2;

pub const IDX_HANGING: usize = IDX_THREAT_BY_KING + NUM_THREAT_BY_KING; // 628
pub const NUM_HANGING: usize = 2;

pub const IDX_THREAT_BY_SAFE_PAWN: usize = IDX_HANGING + NUM_HANGING; // 630
pub const NUM_THREAT_BY_SAFE_PAWN: usize = 2;

pub const IDX_THREAT_BY_PAWN_PUSH: usize = IDX_THREAT_BY_SAFE_PAWN + NUM_THREAT_BY_SAFE_PAWN; // 632
pub const NUM_THREAT_BY_PAWN_PUSH: usize = 2;

// Piece eval constants
pub const IDX_OUTPOST: usize = IDX_THREAT_BY_PAWN_PUSH + NUM_THREAT_BY_PAWN_PUSH; // 634
pub const NUM_OUTPOST: usize = 4; // [knight] mg/eg, [bishop] mg/eg

pub const IDX_REACHABLE_OUTPOST: usize = IDX_OUTPOST + NUM_OUTPOST; // 638
pub const NUM_REACHABLE_OUTPOST: usize = 2;

pub const IDX_MINOR_BEHIND_PAWN: usize = IDX_REACHABLE_OUTPOST + NUM_REACHABLE_OUTPOST; // 640
pub const NUM_MINOR_BEHIND_PAWN: usize = 2;

pub const IDX_BISHOP_PAWNS: usize = IDX_MINOR_BEHIND_PAWN + NUM_MINOR_BEHIND_PAWN; // 642
pub const NUM_BISHOP_PAWNS: usize = 2;

pub const IDX_ROOK_ON_FILE: usize = IDX_BISHOP_PAWNS + NUM_BISHOP_PAWNS; // 644
pub const NUM_ROOK_ON_FILE: usize = 4; // [semi-open] mg/eg, [open] mg/eg

pub const IDX_TRAPPED_ROOK: usize = IDX_ROOK_ON_FILE + NUM_ROOK_ON_FILE; // 648
pub const NUM_TRAPPED_ROOK: usize = 2;

// King safety
pub const IDX_KING_ATTACK_WEIGHTS: usize = IDX_TRAPPED_ROOK + NUM_TRAPPED_ROOK; // 650
pub const NUM_KING_ATTACK_WEIGHTS: usize = 4; // knight, bishop, rook, queen

pub const IDX_SAFE_CHECK: usize = IDX_KING_ATTACK_WEIGHTS + NUM_KING_ATTACK_WEIGHTS; // 654
pub const NUM_SAFE_CHECK: usize = 8; // 4 piece types x 2 (single/multiple)

// Shelter / Storm
pub const IDX_SHELTER_STRENGTH: usize = IDX_SAFE_CHECK + NUM_SAFE_CHECK; // 662
pub const NUM_SHELTER_STRENGTH: usize = 28; // 4 x 7

pub const IDX_UNBLOCKED_STORM: usize = IDX_SHELTER_STRENGTH + NUM_SHELTER_STRENGTH; // 690
pub const NUM_UNBLOCKED_STORM: usize = 28; // 4 x 7

// Tempo
pub const IDX_TEMPO: usize = IDX_UNBLOCKED_STORM + NUM_UNBLOCKED_STORM; // 718
pub const NUM_TEMPO: usize = 1;

// Misc piece eval
pub const IDX_KING_PROTECTOR: usize = IDX_TEMPO + NUM_TEMPO; // 719
pub const NUM_KING_PROTECTOR: usize = 4; // [N] mg/eg, [B] mg/eg

pub const IDX_BISHOP_XRAY_PAWNS: usize = IDX_KING_PROTECTOR + NUM_KING_PROTECTOR; // 723
pub const NUM_BISHOP_XRAY_PAWNS: usize = 2;

pub const IDX_LONG_DIAGONAL_BISHOP: usize = IDX_BISHOP_XRAY_PAWNS + NUM_BISHOP_XRAY_PAWNS; // 725
pub const NUM_LONG_DIAGONAL_BISHOP: usize = 2;

pub const IDX_ROOK_ON_QUEEN_FILE: usize = IDX_LONG_DIAGONAL_BISHOP + NUM_LONG_DIAGONAL_BISHOP; // 727
pub const NUM_ROOK_ON_QUEEN_FILE: usize = 2;

pub const IDX_WEAK_QUEEN: usize = IDX_ROOK_ON_QUEEN_FILE + NUM_ROOK_ON_QUEEN_FILE; // 729
pub const NUM_WEAK_QUEEN: usize = 2;

pub const IDX_QUEEN_INFILTRATION: usize = IDX_WEAK_QUEEN + NUM_WEAK_QUEEN; // 731
pub const NUM_QUEEN_INFILTRATION: usize = 2;

pub const IDX_PAWNLESS_FLANK: usize = IDX_QUEEN_INFILTRATION + NUM_QUEEN_INFILTRATION; // 733
pub const NUM_PAWNLESS_FLANK: usize = 2;

pub const IDX_FLANK_ATTACKS: usize = IDX_PAWNLESS_FLANK + NUM_PAWNLESS_FLANK; // 735
pub const NUM_FLANK_ATTACKS: usize = 2;

pub const IDX_RESTRICTED_PIECE: usize = IDX_FLANK_ATTACKS + NUM_FLANK_ATTACKS; // 737
pub const NUM_RESTRICTED_PIECE: usize = 2;

pub const IDX_WEAK_QUEEN_PROTECTION: usize = IDX_RESTRICTED_PIECE + NUM_RESTRICTED_PIECE; // 739
pub const NUM_WEAK_QUEEN_PROTECTION: usize = 2;

pub const IDX_KNIGHT_ON_QUEEN: usize = IDX_WEAK_QUEEN_PROTECTION + NUM_WEAK_QUEEN_PROTECTION; // 741
pub const NUM_KNIGHT_ON_QUEEN: usize = 2;

pub const IDX_SLIDER_ON_QUEEN: usize = IDX_KNIGHT_ON_QUEEN + NUM_KNIGHT_ON_QUEEN; // 743
pub const NUM_SLIDER_ON_QUEEN: usize = 2;

pub const IDX_BAD_OUTPOST: usize = IDX_SLIDER_ON_QUEEN + NUM_SLIDER_ON_QUEEN; // 745
pub const NUM_BAD_OUTPOST: usize = 2;

pub const IDX_BISHOP_ON_KING_RING: usize = IDX_BAD_OUTPOST + NUM_BAD_OUTPOST; // 747
pub const NUM_BISHOP_ON_KING_RING: usize = 2;

pub const IDX_ROOK_ON_KING_RING: usize = IDX_BISHOP_ON_KING_RING + NUM_BISHOP_ON_KING_RING; // 749
pub const NUM_ROOK_ON_KING_RING: usize = 2;

// King danger linear coefficients (not Score-based, single values)
pub const IDX_KING_DANGER_WEAK_RING: usize = IDX_ROOK_ON_KING_RING + NUM_ROOK_ON_KING_RING; // 751
pub const IDX_KING_DANGER_UNSAFE_CHECK: usize = IDX_KING_DANGER_WEAK_RING + 1; // 752
pub const IDX_KING_DANGER_BLOCKERS: usize = IDX_KING_DANGER_UNSAFE_CHECK + 1; // 753
pub const IDX_KING_DANGER_ATTACKS_COUNT: usize = IDX_KING_DANGER_BLOCKERS + 1; // 754
pub const IDX_KING_DANGER_NO_QUEEN: usize = IDX_KING_DANGER_ATTACKS_COUNT + 1; // 755
pub const IDX_KING_DANGER_KNIGHT_DEF: usize = IDX_KING_DANGER_NO_QUEEN + 1; // 756
pub const IDX_KING_DANGER_BASE: usize = IDX_KING_DANGER_KNIGHT_DEF + 1; // 757

pub const TOTAL_PARAMS: usize = IDX_KING_DANGER_BASE + 1; // 758

// ============================================================================
// EvalParams
// ============================================================================

#[derive(Clone)]
pub struct EvalParams {
    pub params: Vec<f64>,
}

impl EvalParams {
    pub fn from_defaults() -> Self {
        let mut p = vec![0.0f64; TOTAL_PARAMS];

        // Piece values
        let piece_vals: [(i16, i16); 5] = [
            (124, 206),   // pawn
            (781, 854),   // knight
            (825, 915),   // bishop
            (1276, 1380), // rook
            (2538, 2682), // queen
        ];
        for (i, &(mg, eg)) in piece_vals.iter().enumerate() {
            p[IDX_PIECE_VALUES + i * 2] = mg as f64;
            p[IDX_PIECE_VALUES + i * 2 + 1] = eg as f64;
        }

        // Knight PSQT [rank][edge_dist] - 8*4 = 32 entries
        let knight_bonus: [[i32; 8]; 8] = [
            [-175,-96, -92,-65, -74,-49, -73,-21],
            [ -77,-67, -41,-54, -27,-18, -15,  8],
            [ -61,-40, -17,-27,   6, -8,  12, 29],
            [ -35,-35,   8, -2,  40, 13,  49, 28],
            [ -34,-45,  13,-16,  44,  9,  51, 39],
            [  -9,-51,  22,-44,  58,-16,  53, 17],
            [ -67,-69, -27,-50,   4,-51,  37, 12],
            [-201,-100,-83,-88, -56,-56, -26,-17],
        ];
        for (rank, row) in knight_bonus.iter().enumerate() {
            for ed in 0..4 {
                let idx = IDX_KNIGHT_PSQT + (rank * 4 + ed) * 2;
                p[idx] = row[ed * 2] as f64;
                p[idx + 1] = row[ed * 2 + 1] as f64;
            }
        }

        // Bishop PSQT
        let bishop_bonus: [[i32; 8]; 8] = [
            [-53,-57,  -5,-30,  -8,-37, -23,-12],
            [-15,-37,   8,-13,  19,-17,   4,  1],
            [ -7,-16,  21, -1,  -5, -2,  17, 10],
            [ -5,-20,  11, -6,  25,  0,  39, 17],
            [-12,-17,  29, -1,  22,-14,  31, 15],
            [-16,-30,   6,  6,   1,  4,  11,  6],
            [-17,-31, -14,-20,   5, -1,   0,  1],
            [-48,-46,   1,-42, -14,-37, -23,-24],
        ];
        for (rank, row) in bishop_bonus.iter().enumerate() {
            for ed in 0..4 {
                let idx = IDX_BISHOP_PSQT + (rank * 4 + ed) * 2;
                p[idx] = row[ed * 2] as f64;
                p[idx + 1] = row[ed * 2 + 1] as f64;
            }
        }

        // Rook PSQT
        let rook_bonus: [[i32; 8]; 8] = [
            [-31, -9, -20,-13, -14,-10,  -5, -9],
            [-21,-12, -13, -9,  -8, -1,   6, -2],
            [-25,  6, -11, -8,  -1, -2,   3, -6],
            [-13, -6,  -5,  1,  -4, -9,  -6,  7],
            [-27, -5, -15,  8,  -4,  7,   3, -6],
            [-22,  6,  -2,  1,   6, -7,  12, 10],
            [ -2,  4,  12,  5,  16, 20,  18, -5],
            [-17, 18, -19,  0,  -1, 19,   9, 13],
        ];
        for (rank, row) in rook_bonus.iter().enumerate() {
            for ed in 0..4 {
                let idx = IDX_ROOK_PSQT + (rank * 4 + ed) * 2;
                p[idx] = row[ed * 2] as f64;
                p[idx + 1] = row[ed * 2 + 1] as f64;
            }
        }

        // Queen PSQT
        let queen_bonus: [[i32; 8]; 8] = [
            [  3,-69,  -5,-57,  -5,-47,   4,-26],
            [ -3,-55,   5,-31,   8,-22,  12, -4],
            [ -3,-39,   6,-18,  13, -9,   7,  3],
            [  4,-23,   5, -3,   9, 13,   8, 24],
            [  0,-29,  14, -6,  12,  9,   5, 21],
            [ -4,-38,  10,-18,   6,-12,   8,  1],
            [ -5,-50,   6,-27,  10,-24,   8, -8],
            [ -2,-75,  -2,-52,   1,-43,  -2,-36],
        ];
        for (rank, row) in queen_bonus.iter().enumerate() {
            for ed in 0..4 {
                let idx = IDX_QUEEN_PSQT + (rank * 4 + ed) * 2;
                p[idx] = row[ed * 2] as f64;
                p[idx + 1] = row[ed * 2 + 1] as f64;
            }
        }

        // King PSQT
        let king_bonus: [[i32; 8]; 8] = [
            [271,  1, 327, 45, 271, 85, 198, 76],
            [278, 53, 303,100, 234,133, 179,135],
            [195, 88, 258,130, 169,169, 120,175],
            [164,103, 190,156, 138,172,  98,172],
            [154, 96, 179,166, 105,199,  70,199],
            [123, 92, 145,172,  81,184,  31,191],
            [ 88, 47, 120,121,  65,116,  33,131],
            [ 59, 11,  89, 59,  45, 73,  -1, 78],
        ];
        for (rank, row) in king_bonus.iter().enumerate() {
            for ed in 0..4 {
                let idx = IDX_KING_PSQT + (rank * 4 + ed) * 2;
                p[idx] = row[ed * 2] as f64;
                p[idx + 1] = row[ed * 2 + 1] as f64;
            }
        }

        // Pawn PSQT [rank 1-6][file 0-7] = 48 entries x 2
        let pawn_bonus: [[i32; 16]; 6] = [
            [  3,-10,  3, -6, 10, 10, 19,  0, 16, 14, 19,  7,  7, -5, -5,-19], // rank 1 (idx 1)
            [ -9,-10,-15,-10, 11,-10, 15,  4, 32,  4, 22,  3,  5, -6,-22, -4],
            [ -4,  6,-23, -2,  6, -8, 20, -4, 40,-13, 17,-12,  4,-10, -8, -9],
            [ 13, 10,  0,  5,-13,  4,  1, -5, 11, -5, -2, -5,-13, 14,  5,  9],
            [  5, 28,-12, 20, -7, 21, 22, 28, -8, 30, -5,  7,-15,  6, -8, 13],
            [ -7,  0,  7,-11, -3, 12,-13, 21,  5, 25,-16, 19, 10,  4, -8,  7],
        ];
        for (rank_idx, row) in pawn_bonus.iter().enumerate() {
            for file in 0..8 {
                let idx = IDX_PAWN_PSQT + (rank_idx * 8 + file) * 2;
                p[idx] = row[file * 2] as f64;
                p[idx + 1] = row[file * 2 + 1] as f64;
            }
        }

        // Mobility knight
        let mob_n: [(i16,i16); 9] = [
            (-62,-81),(-53,-56),(-12,-31),(-4,-16),(3,5),
            (13,11),(22,17),(28,20),(33,25),
        ];
        for (i, &(mg, eg)) in mob_n.iter().enumerate() {
            p[IDX_MOBILITY_KNIGHT + i * 2] = mg as f64;
            p[IDX_MOBILITY_KNIGHT + i * 2 + 1] = eg as f64;
        }

        // Mobility bishop
        let mob_b: [(i16,i16); 14] = [
            (-48,-59),(-20,-23),(16,-3),(26,13),(38,24),
            (51,42),(55,54),(63,57),(63,65),(68,73),
            (81,78),(81,86),(91,88),(98,97),
        ];
        for (i, &(mg, eg)) in mob_b.iter().enumerate() {
            p[IDX_MOBILITY_BISHOP + i * 2] = mg as f64;
            p[IDX_MOBILITY_BISHOP + i * 2 + 1] = eg as f64;
        }

        // Mobility rook
        let mob_r: [(i16,i16); 15] = [
            (-60,-78),(-20,-17),(2,23),(3,39),(3,70),
            (11,99),(22,103),(31,121),(40,134),(40,139),
            (41,158),(48,164),(57,168),(57,169),(62,172),
        ];
        for (i, &(mg, eg)) in mob_r.iter().enumerate() {
            p[IDX_MOBILITY_ROOK + i * 2] = mg as f64;
            p[IDX_MOBILITY_ROOK + i * 2 + 1] = eg as f64;
        }

        // Mobility queen
        let mob_q: [(i16,i16); 28] = [
            (-30,-48),(-12,-30),(-8,-7),(-9,19),(20,40),
            (23,55),(23,59),(35,75),(38,78),(53,96),
            (64,96),(65,100),(65,121),(66,127),(67,131),
            (67,133),(72,136),(72,141),(77,147),(79,150),
            (93,151),(108,168),(108,168),(108,171),(110,182),
            (114,182),(114,192),(116,219),
        ];
        for (i, &(mg, eg)) in mob_q.iter().enumerate() {
            p[IDX_MOBILITY_QUEEN + i * 2] = mg as f64;
            p[IDX_MOBILITY_QUEEN + i * 2 + 1] = eg as f64;
        }

        // Connected pawns (mg-only base values)
        let connected: [i32; 8] = [0, 7, 8, 12, 29, 48, 86, 0];
        for i in 0..8 {
            p[IDX_CONNECTED + i] = connected[i] as f64;
        }

        // Pawn structure penalties
        p[IDX_ISOLATED] = 5.0;      p[IDX_ISOLATED + 1] = 15.0;
        p[IDX_BACKWARD] = 9.0;      p[IDX_BACKWARD + 1] = 24.0;
        p[IDX_DOUBLED] = 11.0;      p[IDX_DOUBLED + 1] = 56.0;
        p[IDX_WEAK_LEVER] = 0.0;    p[IDX_WEAK_LEVER + 1] = 56.0;
        p[IDX_WEAK_UNOPPOSED] = 13.0; p[IDX_WEAK_UNOPPOSED + 1] = 27.0;
        p[IDX_BLOCKED_PAWN] = -11.0; p[IDX_BLOCKED_PAWN + 1] = -4.0;
        p[IDX_BLOCKED_PAWN + 2] = -3.0; p[IDX_BLOCKED_PAWN + 3] = 4.0;

        // Passed pawns
        let passed_rank: [(i16,i16); 8] = [
            (0,0),(0,0),(10,28),(17,33),(15,41),(62,72),(168,177),(276,260),
        ];
        for (i, &(mg, eg)) in passed_rank.iter().enumerate() {
            p[IDX_PASSED_RANK + i * 2] = mg as f64;
            p[IDX_PASSED_RANK + i * 2 + 1] = eg as f64;
        }
        p[IDX_PASSED_FILE] = 11.0; p[IDX_PASSED_FILE + 1] = 8.0;

        // Threats
        let threat_minor: [(i16,i16); 7] = [
            (0,0),(5,32),(57,41),(77,56),(88,119),(79,161),(0,0),
        ];
        for (i, &(mg, eg)) in threat_minor.iter().enumerate() {
            p[IDX_THREAT_BY_MINOR + i * 2] = mg as f64;
            p[IDX_THREAT_BY_MINOR + i * 2 + 1] = eg as f64;
        }
        let threat_rook: [(i16,i16); 7] = [
            (0,0),(3,46),(37,68),(42,60),(0,38),(58,41),(0,0),
        ];
        for (i, &(mg, eg)) in threat_rook.iter().enumerate() {
            p[IDX_THREAT_BY_ROOK + i * 2] = mg as f64;
            p[IDX_THREAT_BY_ROOK + i * 2 + 1] = eg as f64;
        }
        p[IDX_THREAT_BY_KING] = 24.0; p[IDX_THREAT_BY_KING + 1] = 89.0;
        p[IDX_HANGING] = 69.0; p[IDX_HANGING + 1] = 36.0;
        p[IDX_THREAT_BY_SAFE_PAWN] = 173.0; p[IDX_THREAT_BY_SAFE_PAWN + 1] = 94.0;
        p[IDX_THREAT_BY_PAWN_PUSH] = 48.0; p[IDX_THREAT_BY_PAWN_PUSH + 1] = 39.0;

        // Piece eval constants
        p[IDX_OUTPOST] = 56.0; p[IDX_OUTPOST + 1] = 36.0;   // knight
        p[IDX_OUTPOST + 2] = 30.0; p[IDX_OUTPOST + 3] = 23.0; // bishop
        p[IDX_REACHABLE_OUTPOST] = 31.0; p[IDX_REACHABLE_OUTPOST + 1] = 22.0;
        p[IDX_MINOR_BEHIND_PAWN] = 18.0; p[IDX_MINOR_BEHIND_PAWN + 1] = 3.0;
        p[IDX_BISHOP_PAWNS] = 3.0; p[IDX_BISHOP_PAWNS + 1] = 7.0;
        p[IDX_ROOK_ON_FILE] = 19.0; p[IDX_ROOK_ON_FILE + 1] = 7.0;   // semi-open
        p[IDX_ROOK_ON_FILE + 2] = 48.0; p[IDX_ROOK_ON_FILE + 3] = 29.0; // open
        p[IDX_TRAPPED_ROOK] = 55.0; p[IDX_TRAPPED_ROOK + 1] = 13.0;

        // King attack weights
        p[IDX_KING_ATTACK_WEIGHTS] = 81.0;  // knight
        p[IDX_KING_ATTACK_WEIGHTS + 1] = 52.0; // bishop
        p[IDX_KING_ATTACK_WEIGHTS + 2] = 44.0; // rook
        p[IDX_KING_ATTACK_WEIGHTS + 3] = 10.0; // queen

        // Safe checks: [knight single, knight multi, bishop single, bishop multi,
        //               rook single, rook multi, queen single, queen multi]
        p[IDX_SAFE_CHECK] = 792.0;   p[IDX_SAFE_CHECK + 1] = 1283.0;
        p[IDX_SAFE_CHECK + 2] = 645.0; p[IDX_SAFE_CHECK + 3] = 967.0;
        p[IDX_SAFE_CHECK + 4] = 1084.0; p[IDX_SAFE_CHECK + 5] = 1897.0;
        p[IDX_SAFE_CHECK + 6] = 772.0;  p[IDX_SAFE_CHECK + 7] = 1119.0;

        // Shelter strength
        let shelter: [[i32; 7]; 4] = [
            [ -6, 81, 93, 58, 39, 18,  25],
            [-43, 61, 35,-49,-29,-11, -63],
            [-10, 75, 23, -2, 32,  3, -45],
            [-39,-13,-29,-52,-48,-67,-166],
        ];
        for d in 0..4 {
            for r in 0..7 {
                p[IDX_SHELTER_STRENGTH + d * 7 + r] = shelter[d][r] as f64;
            }
        }

        // Unblocked storm
        let storm: [[i32; 7]; 4] = [
            [ 85,-289,-166, 97, 50, 45, 50],
            [ 46, -25, 122, 45, 37,-10, 20],
            [ -6,  51, 168, 34, -2,-22,-14],
            [-15, -11, 101,  4, 11,-15,-29],
        ];
        for d in 0..4 {
            for r in 0..7 {
                p[IDX_UNBLOCKED_STORM + d * 7 + r] = storm[d][r] as f64;
            }
        }

        // Tempo
        p[IDX_TEMPO] = 28.0;

        // King protector
        p[IDX_KING_PROTECTOR] = 8.0; p[IDX_KING_PROTECTOR + 1] = 9.0; // knight mg/eg
        p[IDX_KING_PROTECTOR + 2] = 6.0; p[IDX_KING_PROTECTOR + 3] = 9.0; // bishop mg/eg

        p[IDX_BISHOP_XRAY_PAWNS] = 4.0; p[IDX_BISHOP_XRAY_PAWNS + 1] = 5.0;
        p[IDX_LONG_DIAGONAL_BISHOP] = 45.0; p[IDX_LONG_DIAGONAL_BISHOP + 1] = 0.0;
        p[IDX_ROOK_ON_QUEEN_FILE] = 6.0; p[IDX_ROOK_ON_QUEEN_FILE + 1] = 11.0;
        p[IDX_WEAK_QUEEN] = 56.0; p[IDX_WEAK_QUEEN + 1] = 15.0;
        p[IDX_QUEEN_INFILTRATION] = -2.0; p[IDX_QUEEN_INFILTRATION + 1] = 14.0;
        p[IDX_PAWNLESS_FLANK] = 17.0; p[IDX_PAWNLESS_FLANK + 1] = 95.0;
        p[IDX_FLANK_ATTACKS] = 8.0; p[IDX_FLANK_ATTACKS + 1] = 0.0;
        p[IDX_RESTRICTED_PIECE] = 7.0; p[IDX_RESTRICTED_PIECE + 1] = 7.0;
        p[IDX_WEAK_QUEEN_PROTECTION] = 14.0; p[IDX_WEAK_QUEEN_PROTECTION + 1] = 0.0;
        p[IDX_KNIGHT_ON_QUEEN] = 16.0; p[IDX_KNIGHT_ON_QUEEN + 1] = 11.0;
        p[IDX_SLIDER_ON_QUEEN] = 60.0; p[IDX_SLIDER_ON_QUEEN + 1] = 18.0;
        p[IDX_BAD_OUTPOST] = -7.0; p[IDX_BAD_OUTPOST + 1] = 36.0;
        p[IDX_BISHOP_ON_KING_RING] = 24.0; p[IDX_BISHOP_ON_KING_RING + 1] = 0.0;
        p[IDX_ROOK_ON_KING_RING] = 16.0; p[IDX_ROOK_ON_KING_RING + 1] = 0.0;

        // King danger linear coefficients
        p[IDX_KING_DANGER_WEAK_RING] = 185.0;
        p[IDX_KING_DANGER_UNSAFE_CHECK] = 148.0;
        p[IDX_KING_DANGER_BLOCKERS] = 98.0;
        p[IDX_KING_DANGER_ATTACKS_COUNT] = 69.0;
        p[IDX_KING_DANGER_NO_QUEEN] = -873.0;
        p[IDX_KING_DANGER_KNIGHT_DEF] = -100.0;
        p[IDX_KING_DANGER_BASE] = 37.0;

        EvalParams { params: p }
    }

    pub fn get(&self, idx: usize) -> f64 {
        self.params[idx]
    }

    pub fn set(&mut self, idx: usize, val: f64) {
        self.params[idx] = val;
    }

    pub fn len(&self) -> usize {
        self.params.len()
    }

    pub fn is_empty(&self) -> bool {
        self.params.is_empty()
    }

    /// Get a Score (mg, eg) from a pair of params at idx
    pub fn get_score(&self, idx: usize) -> (f64, f64) {
        (self.params[idx], self.params[idx + 1])
    }

    /// Generate parameter names for debugging/output
    pub fn param_names() -> Vec<String> {
        let mut names = Vec::with_capacity(TOTAL_PARAMS);

        let piece_names = ["pawn", "knight", "bishop", "rook", "queen"];
        for pn in &piece_names {
            names.push(format!("{}_value_mg", pn));
            names.push(format!("{}_value_eg", pn));
        }

        for pn in &["knight", "bishop", "rook", "queen", "king"] {
            for rank in 0..8 {
                for ed in 0..4 {
                    names.push(format!("{}_psqt_r{}_ed{}_mg", pn, rank, ed));
                    names.push(format!("{}_psqt_r{}_ed{}_eg", pn, rank, ed));
                }
            }
        }

        for rank_idx in 0..6 {
            for file in 0..8 {
                names.push(format!("pawn_psqt_r{}_f{}_mg", rank_idx + 1, file));
                names.push(format!("pawn_psqt_r{}_f{}_eg", rank_idx + 1, file));
            }
        }

        for i in 0..9 { names.push(format!("mobility_knight_{}_mg", i)); names.push(format!("mobility_knight_{}_eg", i)); }
        for i in 0..14 { names.push(format!("mobility_bishop_{}_mg", i)); names.push(format!("mobility_bishop_{}_eg", i)); }
        for i in 0..15 { names.push(format!("mobility_rook_{}_mg", i)); names.push(format!("mobility_rook_{}_eg", i)); }
        for i in 0..28 { names.push(format!("mobility_queen_{}_mg", i)); names.push(format!("mobility_queen_{}_eg", i)); }

        for i in 0..8 { names.push(format!("connected_{}", i)); }

        names.push("isolated_mg".into()); names.push("isolated_eg".into());
        names.push("backward_mg".into()); names.push("backward_eg".into());
        names.push("doubled_mg".into()); names.push("doubled_eg".into());
        names.push("weak_lever_mg".into()); names.push("weak_lever_eg".into());
        names.push("weak_unopposed_mg".into()); names.push("weak_unopposed_eg".into());
        names.push("blocked_pawn_0_mg".into()); names.push("blocked_pawn_0_eg".into());
        names.push("blocked_pawn_1_mg".into()); names.push("blocked_pawn_1_eg".into());

        for i in 0..8 { names.push(format!("passed_rank_{}_mg", i)); names.push(format!("passed_rank_{}_eg", i)); }
        names.push("passed_file_mg".into()); names.push("passed_file_eg".into());

        let pt_names = ["none","pawn","knight","bishop","rook","queen","king"];
        for ptn in &pt_names { names.push(format!("threat_by_minor_{}_mg", ptn)); names.push(format!("threat_by_minor_{}_eg", ptn)); }
        for ptn in &pt_names { names.push(format!("threat_by_rook_{}_mg", ptn)); names.push(format!("threat_by_rook_{}_eg", ptn)); }

        names.push("threat_by_king_mg".into()); names.push("threat_by_king_eg".into());
        names.push("hanging_mg".into()); names.push("hanging_eg".into());
        names.push("threat_by_safe_pawn_mg".into()); names.push("threat_by_safe_pawn_eg".into());
        names.push("threat_by_pawn_push_mg".into()); names.push("threat_by_pawn_push_eg".into());

        names.push("outpost_knight_mg".into()); names.push("outpost_knight_eg".into());
        names.push("outpost_bishop_mg".into()); names.push("outpost_bishop_eg".into());
        names.push("reachable_outpost_mg".into()); names.push("reachable_outpost_eg".into());
        names.push("minor_behind_pawn_mg".into()); names.push("minor_behind_pawn_eg".into());
        names.push("bishop_pawns_mg".into()); names.push("bishop_pawns_eg".into());
        names.push("rook_on_file_semi_mg".into()); names.push("rook_on_file_semi_eg".into());
        names.push("rook_on_file_open_mg".into()); names.push("rook_on_file_open_eg".into());
        names.push("trapped_rook_mg".into()); names.push("trapped_rook_eg".into());

        names.push("king_attack_weight_knight".into());
        names.push("king_attack_weight_bishop".into());
        names.push("king_attack_weight_rook".into());
        names.push("king_attack_weight_queen".into());

        names.push("safe_check_knight_single".into()); names.push("safe_check_knight_multi".into());
        names.push("safe_check_bishop_single".into()); names.push("safe_check_bishop_multi".into());
        names.push("safe_check_rook_single".into()); names.push("safe_check_rook_multi".into());
        names.push("safe_check_queen_single".into()); names.push("safe_check_queen_multi".into());

        for d in 0..4 { for r in 0..7 { names.push(format!("shelter_strength_d{}_r{}", d, r)); } }
        for d in 0..4 { for r in 0..7 { names.push(format!("unblocked_storm_d{}_r{}", d, r)); } }

        names.push("tempo".into());

        names.push("king_protector_knight_mg".into()); names.push("king_protector_knight_eg".into());
        names.push("king_protector_bishop_mg".into()); names.push("king_protector_bishop_eg".into());

        names.push("bishop_xray_pawns_mg".into()); names.push("bishop_xray_pawns_eg".into());
        names.push("long_diagonal_bishop_mg".into()); names.push("long_diagonal_bishop_eg".into());
        names.push("rook_on_queen_file_mg".into()); names.push("rook_on_queen_file_eg".into());
        names.push("weak_queen_mg".into()); names.push("weak_queen_eg".into());
        names.push("queen_infiltration_mg".into()); names.push("queen_infiltration_eg".into());
        names.push("pawnless_flank_mg".into()); names.push("pawnless_flank_eg".into());
        names.push("flank_attacks_mg".into()); names.push("flank_attacks_eg".into());
        names.push("restricted_piece_mg".into()); names.push("restricted_piece_eg".into());
        names.push("weak_queen_protection_mg".into()); names.push("weak_queen_protection_eg".into());
        names.push("knight_on_queen_mg".into()); names.push("knight_on_queen_eg".into());
        names.push("slider_on_queen_mg".into()); names.push("slider_on_queen_eg".into());
        names.push("bad_outpost_mg".into()); names.push("bad_outpost_eg".into());
        names.push("bishop_on_king_ring_mg".into()); names.push("bishop_on_king_ring_eg".into());
        names.push("rook_on_king_ring_mg".into()); names.push("rook_on_king_ring_eg".into());

        names.push("king_danger_weak_ring".into());
        names.push("king_danger_unsafe_check".into());
        names.push("king_danger_blockers".into());
        names.push("king_danger_attacks_count".into());
        names.push("king_danger_no_queen".into());
        names.push("king_danger_knight_def".into());
        names.push("king_danger_base".into());

        assert_eq!(names.len(), TOTAL_PARAMS, "param_names count mismatch: {} vs {}", names.len(), TOTAL_PARAMS);
        names
    }

    /// Generate Rust const declarations from current params, ready to paste into evaluate.rs
    pub fn generate_rust_code(&self) -> String {
        let mut out = String::new();
        let p = &self.params;

        out.push_str("// === AUTO-GENERATED by Texel tuner ===\n\n");

        // Piece values
        out.push_str(&format!("const PAWN_VALUE: Score = make_score_const({}, {});\n",
            p[IDX_PIECE_VALUES] as i16, p[IDX_PIECE_VALUES + 1] as i16));
        out.push_str(&format!("const KNIGHT_VALUE: Score = make_score_const({}, {});\n",
            p[IDX_PIECE_VALUES + 2] as i16, p[IDX_PIECE_VALUES + 3] as i16));
        out.push_str(&format!("const BISHOP_VALUE: Score = make_score_const({}, {});\n",
            p[IDX_PIECE_VALUES + 4] as i16, p[IDX_PIECE_VALUES + 5] as i16));
        out.push_str(&format!("const ROOK_VALUE: Score = make_score_const({}, {});\n",
            p[IDX_PIECE_VALUES + 6] as i16, p[IDX_PIECE_VALUES + 7] as i16));
        out.push_str(&format!("const QUEEN_VALUE: Score = make_score_const({}, {});\n\n",
            p[IDX_PIECE_VALUES + 8] as i16, p[IDX_PIECE_VALUES + 9] as i16));

        // PSQT tables
        for (name, base_idx) in &[
            ("KNIGHT_BONUS", IDX_KNIGHT_PSQT),
            ("BISHOP_BONUS", IDX_BISHOP_PSQT),
            ("ROOK_BONUS", IDX_ROOK_PSQT),
            ("QUEEN_BONUS", IDX_QUEEN_PSQT),
            ("KING_BONUS", IDX_KING_PSQT),
        ] {
            out.push_str(&format!("const {}: [[Score; 4]; 8] = [\n", name));
            for rank in 0..8 {
                out.push_str("    [");
                for ed in 0..4 {
                    let idx = base_idx + (rank * 4 + ed) * 2;
                    out.push_str(&format!("s({:>4},{:>4})", p[idx] as i16, p[idx + 1] as i16));
                    if ed < 3 { out.push_str(", "); }
                }
                out.push_str("],\n");
            }
            out.push_str("];\n\n");
        }

        // Pawn PSQT
        out.push_str("const PAWN_BONUS: [[Score; 8]; 8] = [\n");
        out.push_str("    [s(0,0); 8], // rank 1 (no pawns)\n");
        for rank_idx in 0..6 {
            out.push_str("    [");
            for file in 0..8 {
                let idx = IDX_PAWN_PSQT + (rank_idx * 8 + file) * 2;
                out.push_str(&format!("s({:>3},{:>3})", p[idx] as i16, p[idx + 1] as i16));
                if file < 7 { out.push_str(", "); }
            }
            out.push_str("],\n");
        }
        out.push_str("    [s(0,0); 8], // rank 8 (promotion)\n");
        out.push_str("];\n\n");

        // Mobility tables
        for (name, base_idx, count) in &[
            ("MOBILITY_KNIGHT", IDX_MOBILITY_KNIGHT, 9usize),
            ("MOBILITY_BISHOP", IDX_MOBILITY_BISHOP, 14usize),
            ("MOBILITY_ROOK", IDX_MOBILITY_ROOK, 15usize),
            ("MOBILITY_QUEEN", IDX_MOBILITY_QUEEN, 28usize),
        ] {
            out.push_str(&format!("const {}: [Score; {}] = [\n    ", name, count));
            for i in 0..*count {
                let idx = base_idx + i * 2;
                out.push_str(&format!("s({:>3},{:>4})", p[idx] as i16, p[idx + 1] as i16));
                if i < count - 1 {
                    out.push_str(", ");
                    if (i + 1) % 5 == 0 { out.push_str("\n    "); }
                }
            }
            out.push_str(",\n];\n\n");
        }

        // Connected
        out.push_str("const CONNECTED: [i32; 8] = [");
        for i in 0..8 {
            out.push_str(&format!("{}", p[IDX_CONNECTED + i] as i32));
            if i < 7 { out.push_str(", "); }
        }
        out.push_str("];\n\n");

        // Pawn structure penalties
        out.push_str(&format!("const ISOLATED: Score = s({}, {});\n", p[IDX_ISOLATED] as i16, p[IDX_ISOLATED + 1] as i16));
        out.push_str(&format!("const BACKWARD: Score = s({}, {});\n", p[IDX_BACKWARD] as i16, p[IDX_BACKWARD + 1] as i16));
        out.push_str(&format!("const DOUBLED: Score = s({}, {});\n", p[IDX_DOUBLED] as i16, p[IDX_DOUBLED + 1] as i16));
        out.push_str(&format!("const WEAK_LEVER: Score = s({}, {});\n", p[IDX_WEAK_LEVER] as i16, p[IDX_WEAK_LEVER + 1] as i16));
        out.push_str(&format!("const WEAK_UNOPPOSED: Score = s({}, {});\n", p[IDX_WEAK_UNOPPOSED] as i16, p[IDX_WEAK_UNOPPOSED + 1] as i16));
        out.push_str(&format!("const BLOCKED_PAWN: [Score; 2] = [s({}, {}), s({}, {})];\n\n",
            p[IDX_BLOCKED_PAWN] as i16, p[IDX_BLOCKED_PAWN + 1] as i16,
            p[IDX_BLOCKED_PAWN + 2] as i16, p[IDX_BLOCKED_PAWN + 3] as i16));

        // Passed pawns
        out.push_str("const PASSED_RANK: [Score; 8] = [\n    ");
        for i in 0..8 {
            let idx = IDX_PASSED_RANK + i * 2;
            out.push_str(&format!("s({}, {})", p[idx] as i16, p[idx + 1] as i16));
            if i < 7 { out.push_str(", "); }
            if i == 3 { out.push_str("\n    "); }
        }
        out.push_str(",\n];\n");
        out.push_str(&format!("const PASSED_FILE: Score = s({}, {});\n\n", p[IDX_PASSED_FILE] as i16, p[IDX_PASSED_FILE + 1] as i16));

        // Threats
        out.push_str("const THREAT_BY_MINOR: [Score; 7] = [\n    ");
        for i in 0..7 {
            let idx = IDX_THREAT_BY_MINOR + i * 2;
            out.push_str(&format!("s({}, {})", p[idx] as i16, p[idx + 1] as i16));
            if i < 6 { out.push_str(", "); }
        }
        out.push_str(",\n];\n");

        out.push_str("const THREAT_BY_ROOK: [Score; 7] = [\n    ");
        for i in 0..7 {
            let idx = IDX_THREAT_BY_ROOK + i * 2;
            out.push_str(&format!("s({}, {})", p[idx] as i16, p[idx + 1] as i16));
            if i < 6 { out.push_str(", "); }
        }
        out.push_str(",\n];\n\n");

        out.push_str(&format!("const THREAT_BY_KING: Score = s({}, {});\n", p[IDX_THREAT_BY_KING] as i16, p[IDX_THREAT_BY_KING + 1] as i16));
        out.push_str(&format!("const HANGING: Score = s({}, {});\n", p[IDX_HANGING] as i16, p[IDX_HANGING + 1] as i16));
        out.push_str(&format!("const THREAT_BY_SAFE_PAWN: Score = s({}, {});\n", p[IDX_THREAT_BY_SAFE_PAWN] as i16, p[IDX_THREAT_BY_SAFE_PAWN + 1] as i16));
        out.push_str(&format!("const THREAT_BY_PAWN_PUSH: Score = s({}, {});\n\n", p[IDX_THREAT_BY_PAWN_PUSH] as i16, p[IDX_THREAT_BY_PAWN_PUSH + 1] as i16));

        // Piece constants
        out.push_str(&format!("const OUTPOST: [Score; 2] = [s({}, {}), s({}, {})];\n",
            p[IDX_OUTPOST] as i16, p[IDX_OUTPOST + 1] as i16,
            p[IDX_OUTPOST + 2] as i16, p[IDX_OUTPOST + 3] as i16));
        out.push_str(&format!("const REACHABLE_OUTPOST: Score = s({}, {});\n", p[IDX_REACHABLE_OUTPOST] as i16, p[IDX_REACHABLE_OUTPOST + 1] as i16));
        out.push_str(&format!("const MINOR_BEHIND_PAWN: Score = s({}, {});\n", p[IDX_MINOR_BEHIND_PAWN] as i16, p[IDX_MINOR_BEHIND_PAWN + 1] as i16));
        out.push_str(&format!("const BISHOP_PAWNS: Score = s({}, {});\n", p[IDX_BISHOP_PAWNS] as i16, p[IDX_BISHOP_PAWNS + 1] as i16));
        out.push_str(&format!("const ROOK_ON_FILE: [Score; 2] = [s({}, {}), s({}, {})];\n",
            p[IDX_ROOK_ON_FILE] as i16, p[IDX_ROOK_ON_FILE + 1] as i16,
            p[IDX_ROOK_ON_FILE + 2] as i16, p[IDX_ROOK_ON_FILE + 3] as i16));
        out.push_str(&format!("const TRAPPED_ROOK: Score = s({}, {});\n\n", p[IDX_TRAPPED_ROOK] as i16, p[IDX_TRAPPED_ROOK + 1] as i16));

        // King safety
        out.push_str(&format!("const KING_ATTACK_WEIGHTS: [i32; 7] = [0, 0, {}, {}, {}, {}, 0];\n",
            p[IDX_KING_ATTACK_WEIGHTS] as i32, p[IDX_KING_ATTACK_WEIGHTS + 1] as i32,
            p[IDX_KING_ATTACK_WEIGHTS + 2] as i32, p[IDX_KING_ATTACK_WEIGHTS + 3] as i32));
        out.push_str(&format!("const SAFE_CHECK: [[i32; 2]; 7] = [\n    [0, 0], [0, 0],\n    [{}, {}], [{}, {}], [{}, {}], [{}, {}],\n    [0, 0],\n];\n\n",
            p[IDX_SAFE_CHECK] as i32, p[IDX_SAFE_CHECK + 1] as i32,
            p[IDX_SAFE_CHECK + 2] as i32, p[IDX_SAFE_CHECK + 3] as i32,
            p[IDX_SAFE_CHECK + 4] as i32, p[IDX_SAFE_CHECK + 5] as i32,
            p[IDX_SAFE_CHECK + 6] as i32, p[IDX_SAFE_CHECK + 7] as i32));

        // Shelter / Storm
        out.push_str("const SHELTER_STRENGTH: [[i32; 7]; 4] = [\n");
        for d in 0..4 {
            out.push_str("    [");
            for r in 0..7 {
                out.push_str(&format!("{:>4}", p[IDX_SHELTER_STRENGTH + d * 7 + r] as i32));
                if r < 6 { out.push_str(", "); }
            }
            out.push_str("],\n");
        }
        out.push_str("];\n\n");

        out.push_str("const UNBLOCKED_STORM: [[i32; 7]; 4] = [\n");
        for d in 0..4 {
            out.push_str("    [");
            for r in 0..7 {
                out.push_str(&format!("{:>4}", p[IDX_UNBLOCKED_STORM + d * 7 + r] as i32));
                if r < 6 { out.push_str(", "); }
            }
            out.push_str("],\n");
        }
        out.push_str("];\n\n");

        out.push_str(&format!("const TEMPO: Value = {};\n\n", p[IDX_TEMPO] as i32));

        // Remaining piece constants
        out.push_str(&format!("const KING_PROTECTOR: [Score; 2] = [s({}, {}), s({}, {})];\n",
            p[IDX_KING_PROTECTOR] as i16, p[IDX_KING_PROTECTOR + 1] as i16,
            p[IDX_KING_PROTECTOR + 2] as i16, p[IDX_KING_PROTECTOR + 3] as i16));
        out.push_str(&format!("const BISHOP_XRAY_PAWNS: Score = s({}, {});\n", p[IDX_BISHOP_XRAY_PAWNS] as i16, p[IDX_BISHOP_XRAY_PAWNS + 1] as i16));
        out.push_str(&format!("const LONG_DIAGONAL_BISHOP: Score = s({}, {});\n", p[IDX_LONG_DIAGONAL_BISHOP] as i16, p[IDX_LONG_DIAGONAL_BISHOP + 1] as i16));
        out.push_str(&format!("const ROOK_ON_QUEEN_FILE: Score = s({}, {});\n", p[IDX_ROOK_ON_QUEEN_FILE] as i16, p[IDX_ROOK_ON_QUEEN_FILE + 1] as i16));
        out.push_str(&format!("const WEAK_QUEEN: Score = s({}, {});\n", p[IDX_WEAK_QUEEN] as i16, p[IDX_WEAK_QUEEN + 1] as i16));
        out.push_str(&format!("const QUEEN_INFILTRATION: Score = s({}, {});\n", p[IDX_QUEEN_INFILTRATION] as i16, p[IDX_QUEEN_INFILTRATION + 1] as i16));
        out.push_str(&format!("const PAWNLESS_FLANK: Score = s({}, {});\n", p[IDX_PAWNLESS_FLANK] as i16, p[IDX_PAWNLESS_FLANK + 1] as i16));
        out.push_str(&format!("const FLANK_ATTACKS: Score = s({}, {});\n", p[IDX_FLANK_ATTACKS] as i16, p[IDX_FLANK_ATTACKS + 1] as i16));
        out.push_str(&format!("const RESTRICTED_PIECE: Score = s({}, {});\n", p[IDX_RESTRICTED_PIECE] as i16, p[IDX_RESTRICTED_PIECE + 1] as i16));
        out.push_str(&format!("const WEAK_QUEEN_PROTECTION: Score = s({}, {});\n", p[IDX_WEAK_QUEEN_PROTECTION] as i16, p[IDX_WEAK_QUEEN_PROTECTION + 1] as i16));
        out.push_str(&format!("const KNIGHT_ON_QUEEN: Score = s({}, {});\n", p[IDX_KNIGHT_ON_QUEEN] as i16, p[IDX_KNIGHT_ON_QUEEN + 1] as i16));
        out.push_str(&format!("const SLIDER_ON_QUEEN: Score = s({}, {});\n", p[IDX_SLIDER_ON_QUEEN] as i16, p[IDX_SLIDER_ON_QUEEN + 1] as i16));
        out.push_str(&format!("const BAD_OUTPOST: Score = s({}, {});\n", p[IDX_BAD_OUTPOST] as i16, p[IDX_BAD_OUTPOST + 1] as i16));
        out.push_str(&format!("const BISHOP_ON_KING_RING: Score = s({}, {});\n", p[IDX_BISHOP_ON_KING_RING] as i16, p[IDX_BISHOP_ON_KING_RING + 1] as i16));
        out.push_str(&format!("const ROOK_ON_KING_RING: Score = s({}, {});\n", p[IDX_ROOK_ON_KING_RING] as i16, p[IDX_ROOK_ON_KING_RING + 1] as i16));

        out.push_str("\n// === END AUTO-GENERATED ===\n");
        out
    }
}
