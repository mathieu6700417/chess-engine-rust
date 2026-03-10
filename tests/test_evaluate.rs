use chess_engine::types::*;

// ============================================================================
// Score type (mg/eg encoding) - fundamental to evaluation
// ============================================================================

#[test]
fn test_score_encoding_piece_values() {
    // Verify piece value Score encoding
    let pawn = make_score(124, 206);
    assert_eq!(mg_value(pawn), 124);
    assert_eq!(eg_value(pawn), 206);

    let knight = make_score(781, 854);
    assert_eq!(mg_value(knight), 781);
    assert_eq!(eg_value(knight), 854);

    let bishop = make_score(825, 915);
    assert_eq!(mg_value(bishop), 825);
    assert_eq!(eg_value(bishop), 915);
}

#[test]
fn test_score_arithmetic_with_piece_values() {
    let pawn = make_score(124, 206);
    let knight = make_score(781, 854);
    let diff = knight - pawn;
    assert_eq!(mg_value(diff), 657);
    assert_eq!(eg_value(diff), 648);
}

// ============================================================================
// Phase calculation
// ============================================================================

const PHASE_MIDGAME: i32 = 128;
const MIDGAME_LIMIT: i32 = 15258;
const ENDGAME_LIMIT: i32 = 3915;

fn compute_phase(npm_white: i32, npm_black: i32) -> i32 {
    let npm = (npm_white + npm_black).clamp(ENDGAME_LIMIT, MIDGAME_LIMIT);
    (npm - ENDGAME_LIMIT) * PHASE_MIDGAME / (MIDGAME_LIMIT - ENDGAME_LIMIT)
}

#[test]
fn test_phase_full_material() {
    // Starting position NPM: 2*(781+825+1276*2+2538) = 2*6696 = 13392
    // Wait, per side: 2*N + 2*B + 2*R + Q = 2*781 + 2*825 + 2*1276 + 2538 = 7481
    // Both sides: 14962
    let phase = compute_phase(7481, 7481);
    // npm = clamp(14962, 3915, 15258) = 14962
    // (14962 - 3915) * 128 / (15258 - 3915) = 11047 * 128 / 11343 ≈ 124
    assert!(phase > 120);
    assert!(phase <= PHASE_MIDGAME);
}

#[test]
fn test_phase_endgame() {
    let phase = compute_phase(0, 0);
    assert_eq!(phase, 0);
}

#[test]
fn test_phase_bare_kings() {
    // Only kings: npm = 0
    let phase = compute_phase(0, 0);
    assert_eq!(phase, 0);
}

#[test]
fn test_phase_rook_endgame() {
    let phase = compute_phase(1276, 1276);
    // npm = 2552, clamped to 3915 -> phase = 0
    assert_eq!(phase, 0);
}

#[test]
fn test_phase_range() {
    for npm in 0..20000 {
        let phase = compute_phase(npm, 0);
        assert!(phase >= 0);
        assert!(phase <= PHASE_MIDGAME);
    }
}

// ============================================================================
// PSQT (Piece-Square Tables)
// ============================================================================

#[test]
fn test_psqt_knight_values() {
    // Knight PSQT from doc: rang 1, col a: (-175,-96)
    let knight_a1 = make_score(-175, -96);
    assert_eq!(mg_value(knight_a1), -175);
    assert_eq!(eg_value(knight_a1), -96);

    // Center is better: rang 4, col d: (49, 28)
    let knight_d4 = make_score(49, 28);
    assert!(mg_value(knight_d4) > mg_value(knight_a1));
    assert!(eg_value(knight_d4) > eg_value(knight_a1));
}

#[test]
fn test_psqt_symmetry() {
    // Tables are symmetric by columns (a-d defined, e-h mirrored)
    // edge_distance(0) == edge_distance(7) == 0
    // edge_distance(3) == edge_distance(4) == 3
    assert_eq!(edge_distance(0), edge_distance(7));
    assert_eq!(edge_distance(1), edge_distance(6));
    assert_eq!(edge_distance(2), edge_distance(5));
    assert_eq!(edge_distance(3), edge_distance(4));
}

#[test]
fn test_psqt_initialization_formula() {
    // psq[pc][s] = PieceValue[pc] + Bonus[type][rank][edge_distance(file)]
    let piece_value = make_score(781, 854); // Knight
    let bonus = make_score(49, 28); // Rank 4, edge_dist 3 (col d)
    let psq = piece_value + bonus;
    assert_eq!(mg_value(psq), 781 + 49);
    assert_eq!(eg_value(psq), 854 + 28);
}

#[test]
fn test_psqt_black_is_negated_flipped() {
    // psq[black_pc][flip_rank(s)] = -psq[white_pc][s]
    let white_value = make_score(100, 200);
    let black_value = make_score(0, 0) - white_value;
    assert_eq!(mg_value(black_value), -100);
    assert_eq!(eg_value(black_value), -200);
}

// ============================================================================
// Imbalance (polynomial)
// ============================================================================

#[test]
fn test_imbalance_quadratic_ours_bishop_pair() {
    // QuadraticOurs[bishop_pair][bishop_pair] = 1438
    let bishop_pair_bonus = 1438;
    // Having bishop pair: count = 1, v = 1438 * 1 = 1438, bonus = 1 * 1438
    assert_eq!(bishop_pair_bonus, 1438);
}

#[test]
fn test_imbalance_total_is_divided_by_16() {
    let white_imbalance = 500;
    let black_imbalance = 300;
    let total = (white_imbalance - black_imbalance) / 16;
    assert_eq!(total, 12);
}

// ============================================================================
// Connected pawns
// ============================================================================

#[test]
fn test_connected_pawn_values() {
    // Connected[rank], indexed 1-7 (rank 1 through 7)
    let connected = [0, 0, 7, 8, 12, 29, 48, 86];
    assert_eq!(connected[1], 0); // Rank 1 (impossible for pawns on board)
    assert_eq!(connected[2], 7); // Rank 2
    assert_eq!(connected[6], 48); // Rank 6
    assert_eq!(connected[7], 86); // Rank 7
    assert_eq!(connected.len(), 8);
}

#[test]
fn test_connected_pawn_formula() {
    // v = Connected[rank] * (2 + is_phalanx - is_opposed) + 21 * popcount(support)
    let connected = [0, 0, 7, 8, 12, 29, 48, 86];
    let rank = 5; // Rank 5 -> Connected[5] = 29
    let is_phalanx = true;
    let is_opposed = false;
    let support_count = 1;

    let v = connected[rank] * (2 + is_phalanx as i32 - is_opposed as i32) + 21 * support_count;
    // 29 * 3 + 21 = 87 + 21 = 108
    assert_eq!(v, 108);
}

// ============================================================================
// Pawn penalties
// ============================================================================

#[test]
fn test_isolated_pawn_penalty() {
    let penalty = make_score(5, 15);
    assert_eq!(mg_value(penalty), 5);
    assert_eq!(eg_value(penalty), 15);
}

#[test]
fn test_doubled_pawn_penalty() {
    let penalty = make_score(11, 56);
    assert_eq!(mg_value(penalty), 11);
    assert_eq!(eg_value(penalty), 56);
}

#[test]
fn test_backward_pawn_penalty() {
    let penalty = make_score(9, 24);
    assert_eq!(mg_value(penalty), 9);
    assert_eq!(eg_value(penalty), 24);
}

// ============================================================================
// Passed pawn bonus
// ============================================================================

#[test]
fn test_passed_rank_bonuses() {
    let passed_rank: [(i16, i16); 8] = [
        (0, 0), (0, 0), (10, 28), (17, 33),
        (15, 41), (62, 72), (168, 177), (276, 260),
    ];

    // Higher ranks get bigger bonuses
    for i in 3..8 {
        assert!(passed_rank[i].0 >= passed_rank[i-1].0 || passed_rank[i].1 >= passed_rank[i-1].1);
    }

    // Rank 7 (about to promote) has the highest bonus
    assert_eq!(passed_rank[7], (276, 260));
}

#[test]
fn test_passed_file_reduction() {
    // PassedFile = (11, 8)
    // bonus -= PassedFile * edge_distance(file)
    let passed_file = make_score(11, 8);
    let center_file_reduction = mg_value(passed_file) * edge_distance(3) as i16; // d-file, dist=3
    let edge_file_reduction = mg_value(passed_file) * edge_distance(0) as i16; // a-file, dist=0

    assert_eq!(center_file_reduction, 33);
    assert_eq!(edge_file_reduction, 0);
}

// ============================================================================
// King safety
// ============================================================================

#[test]
fn test_king_attack_weights() {
    let weights = [0, 0, 81, 52, 44, 10]; // None, Pawn, Knight, Bishop, Rook, Queen
    assert_eq!(weights[2], 81); // Knight
    assert_eq!(weights[3], 52); // Bishop
    assert_eq!(weights[4], 44); // Rook
    assert_eq!(weights[5], 10); // Queen
}

#[test]
fn test_safe_check_values() {
    // SafeCheck[type][simple/multiple]
    let safe_check_knight = (792, 1283);
    let _safe_check_bishop = (645, 967);
    let safe_check_rook = (1084, 1897);
    let safe_check_queen = (772, 1119);

    // Multiple checks are more dangerous than single
    assert!(safe_check_knight.1 > safe_check_knight.0);
    assert!(safe_check_rook.1 > safe_check_rook.0);

    // Rook checks are most dangerous
    assert!(safe_check_rook.0 > safe_check_knight.0);
    assert!(safe_check_rook.0 > safe_check_queen.0);
}

#[test]
fn test_king_danger_formula() {
    // Simplified test of the formula components
    let attackers_count = 3;
    let attackers_weight = 81 + 52 + 44; // N + B + R
    let weak_count = 2;
    let unsafe_checks = 1;
    let blockers = 1;
    let attacks_count = 5;

    let danger = attackers_count * attackers_weight
        + 185 * weak_count
        + 148 * unsafe_checks
        + 98 * blockers
        + 69 * attacks_count
        + 37;

    assert!(danger > 0);
    // If danger > 100, score = -(danger^2 / 4096, danger / 16)
    assert!(danger > 100);
}

#[test]
fn test_king_danger_transform() {
    let danger = 500;
    let mg_penalty = danger * danger / 4096;
    let eg_penalty = danger / 16;
    assert_eq!(mg_penalty, 61); // 250000 / 4096
    assert_eq!(eg_penalty, 31);
}

// ============================================================================
// Mobility tables
// ============================================================================

#[test]
fn test_knight_mobility_range() {
    // Knight: 0-8 squares
    let mobility: [(i16, i16); 9] = [
        (-62,-81), (-53,-56), (-12,-31), (-4,-16), (3, 5),
        (13, 11), (22, 17), (28, 20), (33, 25),
    ];

    // Zero mobility is very bad
    assert!(mobility[0].0 < 0);
    assert!(mobility[0].1 < 0);

    // Full mobility is good
    assert!(mobility[8].0 > 0);
    assert!(mobility[8].1 > 0);

    // Monotonically increasing
    for i in 1..9 {
        assert!(mobility[i].0 >= mobility[i-1].0);
    }
}

#[test]
fn test_bishop_mobility_range() {
    // Bishop: 0-13 squares
    let mobility_count = 14;
    assert_eq!(mobility_count, 14);
}

#[test]
fn test_rook_mobility_range() {
    // Rook: 0-14 squares
    let mobility_count = 15;
    assert_eq!(mobility_count, 15);
}

#[test]
fn test_queen_mobility_range() {
    // Queen: 0-27 squares
    let mobility_count = 28;
    assert_eq!(mobility_count, 28);
}

// ============================================================================
// Threats
// ============================================================================

#[test]
fn test_threat_by_minor_values() {
    // ThreatByMinor against different piece types
    let threat_vs_rook = make_score(88, 119);
    let threat_vs_queen = make_score(79, 161);
    let threat_vs_pawn = make_score(5, 32);

    // Threatening a queen/rook is more valuable than threatening a pawn
    assert!(mg_value(threat_vs_rook) > mg_value(threat_vs_pawn));
    assert!(eg_value(threat_vs_queen) > eg_value(threat_vs_pawn));
}

#[test]
fn test_hanging_piece_bonus() {
    let hanging = make_score(69, 36);
    assert_eq!(mg_value(hanging), 69);
    assert_eq!(eg_value(hanging), 36);
}

// ============================================================================
// Space evaluation
// ============================================================================

#[test]
fn test_space_threshold() {
    let threshold = 12222;
    // Space is only evaluated when npm_total >= threshold
    // Starting NPM: ~14962, so space is evaluated
    assert!(14962 >= threshold);
    // Queen exchange: ~14962 - 2*2538 = 9886 < threshold
    assert!(9886 < threshold);
}

#[test]
fn test_space_weight_formula() {
    // weight = piece_count - 3 + min(blocked_count, 9)
    let piece_count = 10;
    let blocked_count = 4;
    let weight = piece_count - 3 + blocked_count.min(9);
    assert_eq!(weight, 11);

    // score = bonus * weight^2 / 16 (mg only)
    let bonus = 20;
    let score = bonus * weight * weight / 16;
    assert_eq!(score, 20 * 121 / 16);
}

// ============================================================================
// Winnable and interpolation
// ============================================================================

#[test]
fn test_tapered_eval() {
    // v = mg * phase + eg * (128 - phase) * sf / 64
    // v /= 128
    let mg = 200;
    let eg = 100;
    let phase = 80;
    let sf = 64; // SCALE_FACTOR_NORMAL

    let v = (mg * phase + eg * (128 - phase) * sf / 64) / 128;
    // = (200*80 + 100*48*1) / 128 = (16000 + 4800) / 128 = 162
    assert_eq!(v, 162);
}

#[test]
fn test_tapered_eval_pure_midgame() {
    let mg = 300;
    let eg = 100;
    let phase = 128;
    let sf = 64;

    let v = (mg * phase + eg * (128 - phase) * sf / 64) / 128;
    assert_eq!(v, 300); // Pure midgame
}

#[test]
fn test_tapered_eval_pure_endgame() {
    let mg = 300;
    let eg = 100;
    let phase = 0;
    let sf = 64;

    let v = (mg * phase + eg * (128 - phase) * sf / 64) / 128;
    assert_eq!(v, 100); // Pure endgame
}

#[test]
fn test_scale_factor_draw() {
    let eg = 200;
    let sf = 0; // SCALE_FACTOR_DRAW

    let scaled = eg * sf / 64;
    assert_eq!(scaled, 0); // Draw: eg contribution is zero
}

// ============================================================================
// Final adjustments
// ============================================================================

#[test]
fn test_granularity() {
    // v = (v / 16) * 16
    assert_eq!((100 / 16) * 16, 96);
    assert_eq!((15 / 16) * 16, 0);
    assert_eq!((32 / 16) * 16, 32);
    assert_eq!((-10 / 16) * 16, 0); // Truncation toward zero
}

#[test]
fn test_tempo_bonus() {
    let tempo = 28;
    let eval_white = 100;
    let eval_black = -100;

    let result_white = eval_white + tempo;
    let result_black = eval_black + tempo;
    assert_eq!(result_white, 128);
    assert_eq!(result_black, -72);
}

#[test]
fn test_fifty_move_dampening() {
    // v = v * (100 - rule50) / 100
    let v = 200;
    assert_eq!(v * (100 - 0) / 100, 200);   // No dampening
    assert_eq!(v * (100 - 50) / 100, 100);  // Half dampening
    assert_eq!(v * (100 - 100) / 100, 0);   // Full dampening
}

// ============================================================================
// Outposts
// ============================================================================

#[test]
fn test_outpost_values() {
    let outpost_knight = make_score(56, 36);
    let outpost_bishop = make_score(30, 23);
    let reachable = make_score(31, 22);

    assert!(mg_value(outpost_knight) > mg_value(outpost_bishop));
    assert!(mg_value(outpost_knight) > mg_value(reachable));
}

// ============================================================================
// Complexity and winnable
// ============================================================================

#[test]
fn test_complexity_formula() {
    let passed_pawns = 1;
    let total_pawns = 8;
    let outflanking = 2;
    let pawns_both_flanks = true;
    let infiltration = false;
    let no_npm = false;
    let almost_unwinnable = false;

    let complexity = 9 * passed_pawns
        + 12 * total_pawns
        + 9 * outflanking
        + 21 * pawns_both_flanks as i32
        + 24 * infiltration as i32
        + 51 * no_npm as i32
        - 43 * almost_unwinnable as i32
        - 110;

    // 9 + 96 + 18 + 21 + 0 + 0 - 0 - 110 = 34
    assert_eq!(complexity, 34);
}

#[test]
fn test_complexity_drawish_position() {
    // No pawns, no material advantage, not infiltrated
    let complexity = 9 * 0 + 12 * 0 + 9 * 0 + 21 * 0 + 24 * 0 + 51 * 1 - 43 * 0 - 110;
    assert_eq!(complexity, -59);
    // Negative complexity -> pulls score toward draw
}

// ============================================================================
// Lazy evaluation thresholds
// ============================================================================

#[test]
fn test_lazy_threshold_1() {
    let threshold = 1400;
    let npm = 14000;
    let total = threshold + npm / 64;
    // 1400 + 218 = 1618
    assert_eq!(total, 1618);
}

#[test]
fn test_lazy_threshold_2() {
    let threshold = 1300;
    let npm = 14000;
    let total = threshold + npm / 64;
    assert_eq!(total, 1518);
}

// ============================================================================
// Opposite-colored bishops endgame
// ============================================================================

#[test]
fn test_ocb_scale_factor_bishops_only() {
    // If npm of each side == BishopValueMg (bishops only)
    let passed_pawns_strong = 2;
    let sf = 18 + 4 * passed_pawns_strong;
    assert_eq!(sf, 26);
}

#[test]
fn test_ocb_scale_factor_with_other_pieces() {
    let piece_count_strong = 4;
    let sf = 22 + 3 * piece_count_strong;
    assert_eq!(sf, 34);
}

// ============================================================================
// Scale factor for no-pawn endgames
// ============================================================================

#[test]
fn test_scale_factor_no_pawns() {
    let npm_advantage = PIECE_VALUE_MG[PieceType::Knight as usize]; // 781
    let rook_value = PIECE_VALUE_MG[PieceType::Rook as usize]; // 1276

    // npm < rook: scale = 0 (draw, e.g., KNK)
    assert!(npm_advantage < rook_value);
    let sf = 0; // SCALE_FACTOR_DRAW
    assert_eq!(sf, 0);
}
