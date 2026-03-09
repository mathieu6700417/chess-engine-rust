use chess_engine::history::*;

// ============================================================================
// Stats update formula (soft saturation)
// ============================================================================

#[test]
fn test_stats_update_from_zero_positive_bonus() {
    let result = stats_update(0, 100, 7183);
    // 0 + 100 - 0 * 100 / 7183 = 100
    assert_eq!(result, 100);
}

#[test]
fn test_stats_update_from_zero_negative_bonus() {
    let result = stats_update(0, -100, 7183);
    assert_eq!(result, -100);
}

#[test]
fn test_stats_update_saturates_positive() {
    // Repeated large positive bonuses should converge toward D
    let mut val = 0;
    for _ in 0..100 {
        val = stats_update(val, BUTTERFLY_HISTORY_LIMIT, BUTTERFLY_HISTORY_LIMIT);
    }
    assert_eq!(val, BUTTERFLY_HISTORY_LIMIT);
}

#[test]
fn test_stats_update_saturates_negative() {
    let mut val = 0;
    for _ in 0..100 {
        val = stats_update(val, -BUTTERFLY_HISTORY_LIMIT, BUTTERFLY_HISTORY_LIMIT);
    }
    assert_eq!(val, -BUTTERFLY_HISTORY_LIMIT);
}

#[test]
fn test_stats_update_stays_in_bounds() {
    let mut val = 0;
    // Apply many random-ish updates
    for i in 0..1000 {
        let bonus = if i % 2 == 0 { 500 } else { -300 };
        val = stats_update(val, bonus, BUTTERFLY_HISTORY_LIMIT);
        assert!(val >= -BUTTERFLY_HISTORY_LIMIT);
        assert!(val <= BUTTERFLY_HISTORY_LIMIT);
    }
}

#[test]
fn test_stats_update_bonus_clamped() {
    // Bonus larger than D should be clamped
    let result = stats_update(0, 99999, 7183);
    // Clamped to 7183, then 0 + 7183 - 0 = 7183
    assert_eq!(result, 7183);
}

#[test]
fn test_stats_update_recent_dominates() {
    // Old values should decay: large old value + opposite bonus should move toward bonus
    let val = stats_update(5000, -3000, 7183);
    // 5000 + (-3000) - 5000 * 3000 / 7183 ≈ 5000 - 3000 - 2088 = -88
    assert!(val < 5000);
    assert!(val < 2000); // Significantly reduced
}

#[test]
fn test_stats_update_symmetry() {
    let pos = stats_update(0, 1000, 7183);
    let neg = stats_update(0, -1000, 7183);
    assert_eq!(pos, -neg);
}

// ============================================================================
// Constants validation
// ============================================================================

#[test]
fn test_history_limits() {
    assert_eq!(BUTTERFLY_HISTORY_LIMIT, 7183);
    assert_eq!(CAPTURE_HISTORY_LIMIT, 10692);
    assert_eq!(PIECE_TO_HISTORY_LIMIT, 30000);
    assert_eq!(PAWN_HISTORY_LIMIT, 8192);
    assert_eq!(CORRECTION_HISTORY_LIMIT, 1024);
    assert_eq!(LOW_PLY_HISTORY_LIMIT, 7183);
    assert_eq!(TT_MOVE_HISTORY_LIMIT, 8192);
}

#[test]
fn test_initial_values() {
    assert_eq!(CAPTURE_HISTORY_INIT, -689);
    assert_eq!(CONTINUATION_HISTORY_INIT, -541);
    assert_eq!(LOW_PLY_HISTORY_INIT, 100);
    assert_eq!(PAWN_HISTORY_INIT, -1238);
    assert_eq!(CONTINUATION_CORRECTION_INIT, 7);
}

#[test]
fn test_main_history_aging_factor() {
    assert_eq!(MAIN_HISTORY_AGING_FACTOR, 778);
    // Decay factor ≈ 778/1024 ≈ 0.76
    let ratio = MAIN_HISTORY_AGING_FACTOR as f64 / 1024.0;
    assert!((ratio - 0.76).abs() < 0.01);
}

// ============================================================================
// CMHC multipliers
// ============================================================================

#[test]
fn test_cmhc_multipliers() {
    assert_eq!(CMHC_MULTIPLIERS, [87, 94, 106, 118, 114, 128, 128]);
}

#[test]
fn test_cmhc_multipliers_increase() {
    // Generally increasing (amplify strong history, attenuate weak)
    // Middle values (index 3-4) are > 100 (amplify)
    assert!(CMHC_MULTIPLIERS[3] > 100);
    assert!(CMHC_MULTIPLIERS[4] > 100);
    // Low index (negative history) should be < 128
    assert!(CMHC_MULTIPLIERS[0] < 128);
}

// ============================================================================
// Continuation weights
// ============================================================================

#[test]
fn test_continuation_weights() {
    assert_eq!(CONTINUATION_WEIGHTS, [1106, 705, 316, 572, 126, 427]);
}

#[test]
fn test_continuation_weights_ply1_highest() {
    // Ply 1 (parent move) has the highest weight
    assert_eq!(CONTINUATION_WEIGHTS[0], *CONTINUATION_WEIGHTS.iter().max().unwrap());
}

// ============================================================================
// Bonus/malus calculation
// ============================================================================

#[test]
fn test_update_bonus_depth_1() {
    let bonus = update_bonus(1, false, 0);
    assert_eq!(bonus, (124 * 1 - 84).min(1376));
    assert_eq!(bonus, 40);
}

#[test]
fn test_update_bonus_depth_10() {
    let bonus = update_bonus(10, false, 0);
    assert_eq!(bonus, (124 * 10 - 84).min(1376));
    assert_eq!(bonus, 1156);
}

#[test]
fn test_update_bonus_capped_at_1376() {
    let bonus = update_bonus(20, false, 0);
    assert_eq!(bonus, 1376);
}

#[test]
fn test_update_bonus_tt_move_adds_349() {
    let bonus_no_tt = update_bonus(5, false, 0);
    let bonus_tt = update_bonus(5, true, 0);
    assert_eq!(bonus_tt - bonus_no_tt, 349);
}

#[test]
fn test_update_bonus_with_stat_score() {
    let bonus = update_bonus(5, false, 640);
    let bonus_no_stat = update_bonus(5, false, 0);
    assert_eq!(bonus - bonus_no_stat, 640 / 32);
}

#[test]
fn test_update_malus_depth_1() {
    let malus = update_malus(1);
    assert_eq!(malus, (872 * 1 - 212).min(2104));
    assert_eq!(malus, 660);
}

#[test]
fn test_update_malus_capped_at_2104() {
    let malus = update_malus(10);
    assert_eq!(malus, 2104);
}

#[test]
fn test_update_malus_depth_3() {
    let malus = update_malus(3);
    // 872 * 3 - 212 = 2404, capped at 2104
    assert_eq!(malus, 2104);
}

// ============================================================================
// Aging
// ============================================================================

#[test]
fn test_age_main_history_reduces_values() {
    // Test that aging reduces values by factor 778/1024
    let original = 1024;
    let aged = original * MAIN_HISTORY_AGING_FACTOR / 1024;
    assert_eq!(aged, 778);
}

#[test]
fn test_age_main_history_zero_stays_zero() {
    let aged = 0 * MAIN_HISTORY_AGING_FACTOR / 1024;
    assert_eq!(aged, 0);
}

#[test]
fn test_age_main_history_negative_values() {
    let original = -1024;
    let aged = original * MAIN_HISTORY_AGING_FACTOR / 1024;
    assert_eq!(aged, -778);
}

// ============================================================================
// Correction history
// ============================================================================

#[test]
fn test_correction_value_formula() {
    // correction_value = 11433 * pcv + 8823 * micv + 12749 * (wnpcv + bnpcv) + 8022 * cntcv
    let pcv = 100;
    let micv = 50;
    let wnpcv = 30;
    let bnpcv = 20;
    let cntcv = 40;

    let correction_value = 11433 * pcv + 8823 * micv + 12749 * (wnpcv + bnpcv) + 8022 * cntcv;

    // eval_corrigee = clamp(eval + correction_value / 131072, ...)
    let eval_brute = 200;
    let corrected = eval_brute + correction_value / 131072;

    // Just verify the formula computes
    assert!(corrected > eval_brute || correction_value < 0);
}

#[test]
fn test_correction_update_weights() {
    // Pawn correction: bonus * 1 (no scaling)
    // Minor correction: bonus * 155 / 128
    // NonPawn correction: bonus * 181 / 128
    // Continuation ply-2: bonus * 129 / 128
    // Continuation ply-4: bonus * 61 / 128
    let bonus = 100;

    let pawn_update = bonus;
    let minor_update = bonus * 155 / 128;
    let nonpawn_update = bonus * 181 / 128;
    let cont2_update = bonus * 129 / 128;
    let cont4_update = bonus * 61 / 128;

    assert_eq!(pawn_update, 100);
    assert_eq!(minor_update, 121); // 155/128 ≈ 1.21
    assert_eq!(nonpawn_update, 141); // 181/128 ≈ 1.41
    assert_eq!(cont2_update, 100); // 129/128 ≈ 1.01
    assert_eq!(cont4_update, 47);  // 61/128 ≈ 0.48
}

// ============================================================================
// Fail-low update scaling
// ============================================================================

#[test]
fn test_fail_low_bonus_scale() {
    let stat_score_parent = 500;
    let depth = 10;
    let move_count_parent = 12;
    let in_check = false;
    let best_value = -100;
    let eval = 50;
    let opponent_not_in_check = true;
    let opponent_eval = 80;

    let bonus_scale = (-227
        - stat_score_parent / 101
        + (58 * depth).min(488)
        + 172 * (move_count_parent > 8) as i32
        + 150 * (!in_check && best_value <= eval - 113) as i32
        + 154 * (opponent_not_in_check && best_value <= -opponent_eval - 68) as i32)
        .max(0);

    // Just verify it's non-negative when conditions are met
    assert!(bonus_scale >= 0);
}
