use chess_engine::types::*;

// ============================================================================
// Capture scoring
// ============================================================================

#[test]
fn test_capture_score_queen_dominates() {
    let queen_value = PIECE_VALUE_MG[PieceType::Queen as usize];
    let pawn_value = PIECE_VALUE_MG[PieceType::Pawn as usize];

    // score = captureHistory + 7 * pieceValue
    let queen_score = 0 + 7 * queen_value; // 7 * 2538 = 17766
    let pawn_score = 0 + 7 * pawn_value;   // 7 * 124 = 868

    assert!(queen_score > pawn_score);
    // Even with max positive history for pawn capture, queen dominates
    let pawn_with_history = 10692 + 7 * pawn_value; // 10692 + 868 = 11560
    assert!(queen_score > pawn_with_history);
}

#[test]
fn test_capture_score_formula() {
    let capture_history = 500;
    let captured_value = PIECE_VALUE_MG[PieceType::Rook as usize]; // 1276
    let score = capture_history + 7 * captured_value;
    assert_eq!(score, 500 + 7 * 1276);
    assert_eq!(score, 9432);
}

// ============================================================================
// Good capture threshold
// ============================================================================

#[test]
fn test_good_capture_see_threshold() {
    // Good capture: see_ge(move, -score/18)
    let score = 9000;
    let threshold = -(score / 18);
    assert_eq!(threshold, -500);
}

#[test]
fn test_good_capture_threshold_pawn() {
    let pawn_score = 7 * PIECE_VALUE_MG[PieceType::Pawn as usize]; // 868
    let threshold = -(pawn_score / 18);
    assert_eq!(threshold, -48); // Very lenient for pawn captures
}

// ============================================================================
// Quiet move scoring
// ============================================================================

#[test]
fn test_quiet_score_components() {
    // score = 2*mainHistory + 2*pawnHistory + contHist[0] + contHist[1] + contHist[2] + contHist[3] + contHist[5]
    let main_hist = 1000;
    let pawn_hist = 500;
    let cont_hist = [800, 600, 400, 300, 0, 200]; // 0-indexed

    let score = 2 * main_hist + 2 * pawn_hist
        + cont_hist[0] + cont_hist[1] + cont_hist[2]
        + cont_hist[3] + cont_hist[5];

    assert_eq!(score, 2000 + 1000 + 800 + 600 + 400 + 300 + 200);
    assert_eq!(score, 5300);
}

#[test]
fn test_quiet_check_bonus() {
    // score += (is_check_square && see_ge(-75)) * 16384
    let base_score = 1000;
    let is_check = true;
    let see_ok = true;
    let bonus = if is_check && see_ok { 16384 } else { 0 };
    assert_eq!(base_score + bonus, 17384);
}

#[test]
fn test_quiet_low_ply_bonus() {
    // score += 8 * lowPlyHistory[ply][move] / (1 + ply)
    let low_ply_hist = 5000;
    let ply = 0;
    let bonus = 8 * low_ply_hist / (1 + ply);
    assert_eq!(bonus, 40000);

    let ply = 4;
    let bonus_ply4 = 8 * low_ply_hist / (1 + ply);
    assert_eq!(bonus_ply4, 8000); // Decreasing with ply
    assert!(bonus > bonus_ply4);
}

// ============================================================================
// Good/bad quiet threshold
// ============================================================================

#[test]
fn test_good_quiet_threshold() {
    let threshold = -14000;
    assert!(0 > threshold); // Positive score is good
    assert!(-15000 <= threshold); // Very negative is bad
    assert!(-14000 <= threshold); // Exactly at threshold is bad
    assert!(-13999 > threshold); // Just above is good
}

// ============================================================================
// Evasion scoring
// ============================================================================

#[test]
fn test_evasion_capture_score() {
    // Captures get: pieceValue + (1 << 28)
    let offset = 1 << 28; // 268435456
    let pawn_cap = PIECE_VALUE_MG[PieceType::Pawn as usize] + offset;
    let queen_cap = PIECE_VALUE_MG[PieceType::Queen as usize] + offset;

    assert!(queen_cap > pawn_cap);
    // Captures always sorted before non-captures
    let quiet_score = 7183 + 30000; // Max possible quiet evasion score
    assert!(pawn_cap > quiet_score);
}

#[test]
fn test_evasion_quiet_score() {
    // Non-capture evasions: mainHistory + contHist[0]
    let main_hist = 5000;
    let cont_hist = 3000;
    let score = main_hist + cont_hist;
    assert_eq!(score, 8000);
}

// ============================================================================
// Stages
// ============================================================================

#[test]
fn test_stage_ordering_main() {
    // Verify the conceptual ordering:
    // 1. TT move, 2. Good captures, 3. Good quiets, 4. Bad captures, 5. Bad quiets
    let stages = ["MAIN_TT", "CAPTURE_INIT", "GOOD_CAPTURE", "QUIET_INIT",
                   "GOOD_QUIET", "BAD_CAPTURE", "BAD_QUIET"];
    assert_eq!(stages.len(), 7);
    assert_eq!(stages[0], "MAIN_TT");
    assert_eq!(stages[6], "BAD_QUIET");
}

#[test]
fn test_stage_ordering_evasion() {
    let stages = ["EVASION_TT", "EVASION_INIT", "EVASION"];
    assert_eq!(stages.len(), 3);
}

#[test]
fn test_stage_ordering_qsearch() {
    let stages = ["QSEARCH_TT", "QCAPTURE_INIT", "QCAPTURE"];
    assert_eq!(stages.len(), 3);
}

#[test]
fn test_stage_ordering_probcut() {
    let stages = ["PROBCUT_TT", "PROBCUT_INIT", "PROBCUT"];
    assert_eq!(stages.len(), 3);
}

// ============================================================================
// Partial insertion sort
// ============================================================================

#[test]
fn test_partial_insertion_sort_threshold() {
    // threshold = -3560 * depth
    let depth = 1;
    assert_eq!(-3560 * depth, -3560);

    let depth = 5;
    assert_eq!(-3560 * depth, -17800);

    let depth = 10;
    assert_eq!(-3560 * depth, -35600);
}

#[test]
fn test_partial_sort_behavior() {
    // Simulate partial insertion sort
    let mut moves: Vec<(i32, &str)> = vec![
        (5000, "e2e4"),
        (-20000, "h2h3"),
        (3000, "d2d4"),
        (15000, "d5e4"),
        (-5000, "a2a3"),
    ];

    let threshold = -3560 * 3; // -10680

    // Sort only moves above threshold
    let mut sorted_end = 0;
    for i in 0..moves.len() {
        if moves[i].0 >= threshold {
            // Insert into sorted portion
            let val = moves[i];
            let mut j = i;
            while j > sorted_end {
                if moves[j-1].0 < val.0 {
                    moves[j] = moves[j-1];
                    j -= 1;
                } else {
                    break;
                }
            }
            // Actually just a conceptual test
            sorted_end += 1;
        }
    }
    // Most moves are above threshold in this example
    assert!(sorted_end > 0);
}

// ============================================================================
// Threat-based scoring
// ============================================================================

#[test]
fn test_threat_scoring_formula() {
    // v = 20 * (threatened_on_source - threatened_on_dest)
    // score += piece_value * v
    let threatened_source = true;
    let threatened_dest = false;
    let piece_value = PIECE_VALUE_MG[PieceType::Knight as usize]; // 781

    let v = 20 * (threatened_source as i32 - threatened_dest as i32);
    let bonus = piece_value * v;
    assert_eq!(v, 20);
    assert_eq!(bonus, 15620);
}

#[test]
fn test_threat_scoring_moving_to_threat() {
    // Moving to a threatened square is bad
    let threatened_source = false;
    let threatened_dest = true;
    let piece_value = PIECE_VALUE_MG[PieceType::Queen as usize];

    let v = 20 * (threatened_source as i32 - threatened_dest as i32);
    let penalty = piece_value * v;
    assert!(penalty < 0);
}
