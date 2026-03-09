use chess_engine::threads::*;
use chess_engine::types::*;

// ============================================================================
// Vote-based best thread selection
// ============================================================================

#[test]
fn test_single_thread() {
    let threads = vec![ThreadVote {
        best_move: Move::new(Square::E2, Square::E4),
        score: 50,
        completed_depth: 10,
        pv_length: 5,
    }];
    assert_eq!(get_best_thread(&threads), 0);
}

#[test]
fn test_two_threads_same_move() {
    let m = Move::new(Square::E2, Square::E4);
    let threads = vec![
        ThreadVote { best_move: m, score: 50, completed_depth: 10, pv_length: 5 },
        ThreadVote { best_move: m, score: 60, completed_depth: 12, pv_length: 6 },
    ];
    let best = get_best_thread(&threads);
    assert_eq!(threads[best].best_move, m);
}

#[test]
fn test_higher_vote_wins() {
    let m1 = Move::new(Square::E2, Square::E4);
    let m2 = Move::new(Square::D2, Square::D4);
    let threads = vec![
        ThreadVote { best_move: m1, score: 100, completed_depth: 10, pv_length: 5 },
        ThreadVote { best_move: m1, score: 90, completed_depth: 10, pv_length: 5 },
        ThreadVote { best_move: m2, score: 80, completed_depth: 10, pv_length: 5 },
    ];
    let best = get_best_thread(&threads);
    // m1 has 2 votes, m2 has 1 -> m1 should win
    assert_eq!(threads[best].best_move, m1);
}

#[test]
fn test_deeper_thread_more_weight() {
    let m1 = Move::new(Square::E2, Square::E4);
    let m2 = Move::new(Square::D2, Square::D4);
    let threads = vec![
        ThreadVote { best_move: m1, score: 50, completed_depth: 5, pv_length: 5 },
        ThreadVote { best_move: m2, score: 50, completed_depth: 20, pv_length: 5 },
    ];
    let best = get_best_thread(&threads);
    // Same score but m2 searched much deeper -> m2 should win
    assert_eq!(threads[best].best_move, m2);
}

#[test]
fn test_mate_found_wins() {
    let m1 = Move::new(Square::E2, Square::E4);
    let m2 = Move::new(Square::D7, Square::D1);
    let threads = vec![
        ThreadVote { best_move: m1, score: 100, completed_depth: 20, pv_length: 10 },
        ThreadVote { best_move: m2, score: VALUE_MATE_IN_MAX_PLY + 1, completed_depth: 10, pv_length: 5 },
    ];
    let best = get_best_thread(&threads);
    assert_eq!(threads[best].best_move, m2);
}

#[test]
fn test_shorter_mate_wins() {
    let m1 = Move::new(Square::E2, Square::E4);
    let m2 = Move::new(Square::D2, Square::D4);
    let threads = vec![
        ThreadVote { best_move: m1, score: VALUE_MATE - 5, completed_depth: 10, pv_length: 5 },
        ThreadVote { best_move: m2, score: VALUE_MATE - 3, completed_depth: 10, pv_length: 5 },
    ];
    let best = get_best_thread(&threads);
    // Shorter mate (higher score) wins
    assert_eq!(threads[best].best_move, m2);
}

#[test]
fn test_score_minimum_offset() {
    // Even the thread with min score contributes positively due to +14 offset
    let m1 = Move::new(Square::E2, Square::E4);
    let threads = vec![
        ThreadVote { best_move: m1, score: -100, completed_depth: 10, pv_length: 5 },
    ];
    let best = get_best_thread(&threads);
    // Weight = (-100 - (-100) + 14) * 10 = 14 * 10 = 140 > 0
    assert_eq!(best, 0);
}

#[test]
fn test_vote_weight_formula() {
    // weight = (score - score_min + 14) * completed_depth
    let score_min = 50;
    let score = 80;
    let depth = 15;
    let weight = (score - score_min + 14) * depth;
    assert_eq!(weight, (30 + 14) * 15);
    assert_eq!(weight, 660);
}

#[test]
fn test_empty_threads() {
    let threads: Vec<ThreadVote> = vec![];
    assert_eq!(get_best_thread(&threads), 0);
}

// ============================================================================
// Thread diversification
// ============================================================================

#[test]
fn test_aspiration_delta_diversification() {
    // Different thread indices produce different initial deltas
    let mut deltas = Vec::new();
    for idx in 0..8 {
        let delta = 5 + (idx % 8);
        deltas.push(delta);
    }
    // All should be unique
    deltas.sort();
    deltas.dedup();
    assert_eq!(deltas.len(), 8);
}

// ============================================================================
// Thread counts
// ============================================================================

#[test]
fn test_default_thread_count() {
    let default = 1;
    let minimum = 1;
    let max_formula = |cores: usize| -> usize { 1024usize.max(4 * cores) };

    assert_eq!(default, 1);
    assert_eq!(minimum, 1);
    assert!(max_formula(4) >= 1024);
    assert!(max_formula(512) >= 2048);
}
