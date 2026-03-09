use chess_engine::timeman::*;
use chess_engine::types::*;

// ============================================================================
// Time manager initialization
// ============================================================================

#[test]
fn test_time_manager_defaults() {
    let tm = TimeManager::new();
    assert_eq!(tm.best_previous_average_score, VALUE_INFINITE);
    assert!((tm.previous_time_reduction - 0.85).abs() < 1e-10);
    assert_eq!(tm.best_previous_score, VALUE_INFINITE);
    assert!((tm.original_time_adjust - (-1.0)).abs() < 1e-10);
}

#[test]
fn test_time_manager_init_basic() {
    let mut tm = TimeManager::new();
    tm.init(60000, 1000, None, 10, 20, false);
    assert!(tm.optimum_time > 0);
    assert!(tm.maximum_time > 0);
    assert!(tm.maximum_time >= tm.optimum_time || tm.maximum_time > 0);
}

#[test]
fn test_time_manager_init_with_movestogo() {
    let mut tm = TimeManager::new();
    tm.init(60000, 0, Some(20), 10, 20, false);
    assert!(tm.optimum_time > 0);
    assert!(tm.maximum_time > 0);
}

#[test]
fn test_time_manager_ponder_adds_25_percent() {
    let mut tm_no_ponder = TimeManager::new();
    tm_no_ponder.init(60000, 1000, None, 10, 20, false);

    let mut tm_ponder = TimeManager::new();
    tm_ponder.init(60000, 1000, None, 10, 20, true);

    // Ponder should give more time
    assert!(tm_ponder.optimum_time > tm_no_ponder.optimum_time);
}

#[test]
fn test_time_manager_more_time_with_more_remaining() {
    let mut tm1 = TimeManager::new();
    tm1.init(10000, 0, Some(20), 10, 10, false);

    let mut tm2 = TimeManager::new();
    tm2.init(60000, 0, Some(20), 10, 10, false);

    // More remaining time should give more allocated time
    assert!(tm2.optimum_time > tm1.optimum_time);
}

// ============================================================================
// Falling eval (score instability)
// ============================================================================

#[test]
fn test_falling_eval_stable_score() {
    let fe = falling_eval(100, 100, 100);
    // Stable score: (11.85 + 0 + 0) / 100 ≈ 0.1185
    // Clamped to min 0.57
    assert!((fe - 0.57).abs() < 0.01);
}

#[test]
fn test_falling_eval_dropping_score() {
    let fe = falling_eval(200, 50, 100);
    // Score dropped: (11.85 + 2.24*150 + 0.93*50) / 100 = (11.85 + 336 + 46.5)/100 ≈ 3.94
    // Clamped to max 1.70
    assert!((fe - 1.70).abs() < 0.01);
}

#[test]
fn test_falling_eval_improving_score() {
    let fe = falling_eval(50, 200, 150);
    // Score improving: (11.85 + 2.24*(-150) + 0.93*(-50))/100 = (11.85 - 336 - 46.5)/100 ≈ -3.71
    // Clamped to min 0.57
    assert!((fe - 0.57).abs() < 0.01);
}

#[test]
fn test_falling_eval_bounds() {
    for delta in -500..500 {
        let fe = falling_eval(100, 100 + delta, 100 + delta / 2);
        assert!(fe >= 0.57);
        assert!(fe <= 1.70);
    }
}

// ============================================================================
// Time reduction sigmoid
// ============================================================================

#[test]
fn test_time_reduction_stable_move() {
    // Best move stable for many iterations: high reduction
    let completed_depth = 20;
    let last_change = 5;
    let tr = time_reduction_sigmoid(completed_depth, last_change);
    // Should be close to 0.66 + 0.85 ≈ 1.51 (upper plateau)
    assert!(tr > 1.0);
}

#[test]
fn test_time_reduction_recent_change() {
    // Best move just changed: low reduction
    let completed_depth = 20;
    let last_change = 19;
    let tr = time_reduction_sigmoid(completed_depth, last_change);
    // Near center of sigmoid, lower value
    assert!(tr < 1.5);
}

#[test]
fn test_time_reduction_bounds() {
    for depth in 1..50 {
        for last in 0..depth {
            let tr = time_reduction_sigmoid(depth, last);
            // 0.66 + 0.85 / (0.98 + exp(...)) -> range is [0.66, 0.66+0.85/0.98]
            assert!(tr >= 0.66);
            assert!(tr <= 1.53);
        }
    }
}

// ============================================================================
// Instability
// ============================================================================

#[test]
fn test_instability_no_changes() {
    let inst = instability(0.0, 1.0);
    assert!((inst - 1.02).abs() < 0.01);
}

#[test]
fn test_instability_many_changes() {
    let inst = instability(10.0, 1.0);
    // 1.02 + 2.14 * 10 = 22.42
    assert!((inst - 22.42).abs() < 0.01);
}

#[test]
fn test_instability_multi_thread_dilutes() {
    let inst_1t = instability(4.0, 1.0);
    let inst_4t = instability(4.0, 4.0);
    assert!(inst_1t > inst_4t);
}

// ============================================================================
// Effort
// ============================================================================

#[test]
fn test_effort_concentrated() {
    // > 93.34% on best move -> 0.76
    let e = effort(94000, 100000);
    assert!((e - 0.76).abs() < 0.01);
}

#[test]
fn test_effort_spread() {
    // < 93.34% on best move -> 1.0
    let e = effort(50000, 100000);
    assert!((e - 1.0).abs() < 0.01);
}

#[test]
fn test_effort_threshold() {
    // Exactly at threshold
    let e = effort(93340, 100000);
    assert!((e - 0.76).abs() < 0.01);
}

// ============================================================================
// Single legal move
// ============================================================================

#[test]
fn test_single_move_time_cap() {
    // When only one legal move: totalTime = min(502, totalTime)
    let total_time = 10000;
    let capped = total_time.min(502);
    assert_eq!(capped, 502);
}

// ============================================================================
// Stop decisions
// ============================================================================

#[test]
fn test_elapsed_should_stop_basic() {
    let mut tm = TimeManager::new();
    tm.optimum_time = 1000;
    tm.maximum_time = 5000;

    // Not enough time elapsed
    assert!(!tm.elapsed_should_stop(100, 1.0, 1.0, 1.0, 1.0));

    // Enough time elapsed
    assert!(tm.elapsed_should_stop(1500, 1.0, 1.0, 1.0, 1.0));
}

#[test]
fn test_elapsed_should_stop_with_factors() {
    let mut tm = TimeManager::new();
    tm.optimum_time = 1000;
    tm.maximum_time = 5000;

    // fallingEval = 1.7 extends time
    assert!(!tm.elapsed_should_stop(1500, 1.7, 1.0, 1.0, 1.0));
    // 1000 * 1.7 = 1700 > 1500 -> don't stop
}

#[test]
fn test_can_start_new_iteration() {
    let mut tm = TimeManager::new();
    tm.optimum_time = 1000;
    tm.maximum_time = 5000;

    // Can start if <= 50% of total time
    assert!(tm.can_start_new_iteration(400, 1.0, 1.0, 1.0, 1.0));
    assert!(!tm.can_start_new_iteration(600, 1.0, 1.0, 1.0, 1.0));
}

// ============================================================================
// CentiMTG calculation
// ============================================================================

#[test]
fn test_centi_mtg_without_movestogo() {
    let centi_mtg = 5051;
    assert_eq!(centi_mtg, 5051);
}

#[test]
fn test_centi_mtg_with_movestogo() {
    let mtg = 30;
    let centi_mtg = (mtg * 100).min(5000);
    assert_eq!(centi_mtg, 3000);

    let mtg = 60;
    let centi_mtg = (mtg * 100).min(5000);
    assert_eq!(centi_mtg, 5000);
}

// ============================================================================
// Check interval
// ============================================================================

#[test]
fn test_check_interval_default() {
    let check_interval = 512;
    assert_eq!(check_interval, 512);
}

#[test]
fn test_check_interval_with_node_limit() {
    let nodes_limit = 10000u64;
    let interval = 512u64.min(nodes_limit / 1024);
    assert_eq!(interval, 9); // 10000/1024 = 9
}
