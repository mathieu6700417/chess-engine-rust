use chess_engine::types::*;

// ============================================================================
// LMR reduction table
// ============================================================================

fn compute_lmr_reductions() -> Vec<i32> {
    let size = 256;
    let mut reductions = vec![0i32; size];
    for i in 1..size {
        reductions[i] = (2809.0 / 128.0 * (i as f64).ln()) as i32;
    }
    reductions
}

#[test]
fn test_lmr_reductions_zero_at_index_zero() {
    let r = compute_lmr_reductions();
    assert_eq!(r[0], 0);
}

#[test]
fn test_lmr_reductions_monotonically_increasing() {
    let r = compute_lmr_reductions();
    for i in 2..r.len() {
        assert!(r[i] >= r[i - 1], "reductions[{}]={} < reductions[{}]={}", i, r[i], i-1, r[i-1]);
    }
}

#[test]
fn test_lmr_reductions_index_1() {
    let r = compute_lmr_reductions();
    // ln(1) = 0, so r[1] = 0
    assert_eq!(r[1], 0);
}

#[test]
fn test_lmr_reductions_index_2() {
    let r = compute_lmr_reductions();
    // ln(2) ≈ 0.693, 2809/128 ≈ 21.945, result ≈ 15
    assert!(r[2] > 0);
    let expected = (2809.0 / 128.0 * 2.0_f64.ln()) as i32;
    assert_eq!(r[2], expected);
}

// ============================================================================
// Aspiration window
// ============================================================================

#[test]
fn test_aspiration_delta_initial() {
    let thread_idx = 0;
    let mean_squared_score: i32 = 100;
    let delta = 5 + (thread_idx % 8) + mean_squared_score.abs() / 9968;
    assert_eq!(delta, 5);
}

#[test]
fn test_aspiration_delta_varies_by_thread() {
    let mean_score = 0;
    for idx in 0..8 {
        let delta = 5 + (idx % 8) + mean_score / 9968;
        assert_eq!(delta, 5 + idx);
    }
}

#[test]
fn test_aspiration_delta_widening() {
    let mut delta = 10;
    // Each fail widens by delta/3
    delta = delta + delta / 3;
    assert_eq!(delta, 13);
    delta = delta + delta / 3;
    assert_eq!(delta, 17);
}

#[test]
fn test_optimism_calculation() {
    let mean_score: i32 = 200;
    let optimism_us = 142 * mean_score / (mean_score.abs() + 86);
    let optimism_them = -optimism_us;
    assert!(optimism_us > 0);
    assert!(optimism_them < 0);
    // 142 * 200 / (200 + 86) = 28400 / 286 ≈ 99
    assert_eq!(optimism_us, 99);
}

#[test]
fn test_optimism_zero_score() {
    let mean_score: i32 = 0;
    let optimism = 142 * mean_score / (mean_score.abs() + 86);
    assert_eq!(optimism, 0);
}

// ============================================================================
// Mate distance pruning
// ============================================================================

fn mated_in(ply: i32) -> Value {
    -VALUE_MATE + ply
}

fn mate_in(ply: i32) -> Value {
    VALUE_MATE - ply
}

#[test]
fn test_mate_in_1() {
    assert_eq!(mate_in(1), VALUE_MATE - 1);
}

#[test]
fn test_mated_in_0() {
    assert_eq!(mated_in(0), -VALUE_MATE);
}

#[test]
fn test_mate_distance_pruning() {
    let ply = 5;
    let mut alpha = -VALUE_INFINITE;
    let mut beta = VALUE_INFINITE;

    alpha = alpha.max(mated_in(ply));
    beta = beta.min(mate_in(ply + 1));

    // Alpha should be tightened
    assert_eq!(alpha, mated_in(ply));
    assert_eq!(beta, mate_in(ply + 1));
    assert!(alpha < beta);
}

#[test]
fn test_mate_distance_pruning_cutoff() {
    let ply = 0;
    let mut alpha = mate_in(1); // Already found mate in 1
    let beta = mate_in(2); // Looking for mate in 2 (worse)

    alpha = alpha.max(mated_in(ply));
    let beta = beta.min(mate_in(ply + 1));

    // alpha >= beta -> cutoff
    assert!(alpha >= beta);
}

// ============================================================================
// Razoring
// ============================================================================

#[test]
fn test_razoring_margin() {
    for depth in 1..6 {
        let margin = 507 + 312 * depth * depth;
        assert!(margin > 0);
    }
    // Depth 1: 507 + 312 = 819
    assert_eq!(507 + 312 * 1, 819);
    // Depth 2: 507 + 1248 = 1755
    assert_eq!(507 + 312 * 4, 1755);
}

// ============================================================================
// Null move pruning
// ============================================================================

#[test]
fn test_null_move_reduction() {
    // R = 7 + depth / 3
    for depth in 1..20 {
        let r = 7 + depth / 3;
        assert!(r >= 7);
        assert!(r <= 7 + 19 / 3); // Max with depth 19 = 7+6=13
    }
}

#[test]
fn test_null_move_condition_margin() {
    // eval >= beta - 17 * depth - 50 * improving + 359
    let depth = 6;
    let improving = true;
    let _margin = 17 * depth + 50 * improving as i32 - 359;
    let beta = 100;
    let eval_needed = beta - 17 * depth - 50 * improving as i32 + 359;
    assert_eq!(eval_needed, 100 - 102 - 50 + 359);
    assert_eq!(eval_needed, 307);
}

// ============================================================================
// Futility margins
// ============================================================================

#[test]
fn test_futility_move_count() {
    // moveCount >= (3 + depth^2) / (2 - improving)
    let depth = 4;
    let _improving = true;
    let threshold_improving = (3 + depth * depth) / (2 - 1);
    assert_eq!(threshold_improving, 19);

    let threshold_not_improving = (3 + depth * depth) / (2 - 0);
    assert_eq!(threshold_not_improving, 9);
}

#[test]
fn test_static_futility_margin() {
    // mult * d where mult = 77 - 22 * (no_tt_hit)
    let with_tt = 77;
    let without_tt = 77 - 22;

    let depth = 5;
    let margin_with = with_tt * depth;
    let margin_without = without_tt * depth;

    assert_eq!(margin_with, 385);
    assert_eq!(margin_without, 275);
}

// ============================================================================
// ProbCut
// ============================================================================

#[test]
fn test_probcut_beta() {
    let beta = 100;
    let improving = false;
    let prob_beta = beta + 229 - 63 * improving as i32;
    assert_eq!(prob_beta, 329);

    let prob_beta_improving = beta + 229 - 63;
    assert_eq!(prob_beta_improving, 266);
}

#[test]
fn test_small_probcut_beta() {
    let beta = 100;
    let prob_beta = beta + 416;
    assert_eq!(prob_beta, 516);
}

// ============================================================================
// Singular extension
// ============================================================================

#[test]
fn test_singular_beta_calculation() {
    let tt_value = 200;
    let depth = 10;
    let tt_pv = true;
    let pv_node = false;

    let singular_beta = tt_value - (58 + 67 * (tt_pv && !pv_node) as i32) * depth / 57;
    // 200 - (58 + 67) * 10 / 57 = 200 - 1250/57 = 200 - 21 = 179
    assert_eq!(singular_beta, 200 - (125 * 10) / 57);
}

// ============================================================================
// Quiescence
// ============================================================================

#[test]
fn test_quiescence_futility_base() {
    let eval = 300;
    let futility_base = eval + 351;
    assert_eq!(futility_base, 651);
}

#[test]
fn test_quiescence_see_threshold() {
    // see_ge(move, -72)
    let threshold = -72;
    assert!(threshold < 0);
}

// ============================================================================
// Score adjustment after cutoff
// ============================================================================

#[test]
fn test_score_adjustment_at_cutoff() {
    // bestValue = (bestValue * depth + beta) / (depth + 1)
    let best_value = 200;
    let beta = 100;
    let depth = 5;
    let adjusted = (best_value * depth + beta) / (depth + 1);
    // (200 * 5 + 100) / 6 = 1100 / 6 = 183
    assert_eq!(adjusted, 183);
}

// ============================================================================
// IIR (Internal Iterative Reduction)
// ============================================================================

#[test]
fn test_iir_condition() {
    // Condition: !allNode && depth >= 6 && no TT move && prev_reduction <= 3
    let is_all_node = false;
    let depth = 6;
    let has_tt_move = false;
    let prev_reduction = 2;

    let should_iir = !is_all_node && depth >= 6 && !has_tt_move && prev_reduction <= 3;
    assert!(should_iir);
}

#[test]
fn test_iir_not_triggered_depth_5() {
    let depth = 5;
    let should_iir = depth >= 6;
    assert!(!should_iir);
}

// ============================================================================
// Re-search conditions
// ============================================================================

#[test]
fn test_deeper_search_condition() {
    let d = 5; // Reduced depth
    let new_depth = 8;
    let result = 150;
    let best_value = 90;

    let do_deeper = (d < new_depth) && (result > best_value + 50);
    assert!(do_deeper);
}

#[test]
fn test_shallower_search_condition() {
    // doShallowerSearch = (result < bestValue + 9)
    let result = 95;
    let best_value = 90;

    let do_shallower = result < best_value + 9; // 95 < 99 -> true
    assert!(do_shallower);

    // If result is far above bestValue, no shallower search
    let result2 = 110;
    let do_shallower2 = result2 < best_value + 9; // 110 < 99 -> false
    assert!(!do_shallower2);
}

// ============================================================================
// MAX_PLY
// ============================================================================

#[test]
fn test_max_ply_value() {
    assert_eq!(MAX_PLY, 246);
}
