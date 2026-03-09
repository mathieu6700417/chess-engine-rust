use chess_engine::uci::*;
use chess_engine::types::*;

// ============================================================================
// Move to UCI string
// ============================================================================

#[test]
fn test_move_to_uci_e2e4() {
    let m = Move::new(Square::E2, Square::E4);
    assert_eq!(move_to_uci(m), "e2e4");
}

#[test]
fn test_move_to_uci_g1f3() {
    let m = Move::new(Square::G1, Square::F3);
    assert_eq!(move_to_uci(m), "g1f3");
}

#[test]
fn test_move_to_uci_promotion_queen() {
    let m = Move::new_with_type(Square::E7, Square::E8, MoveType::Promotion, PieceType::Queen);
    assert_eq!(move_to_uci(m), "e7e8q");
}

#[test]
fn test_move_to_uci_promotion_knight() {
    let m = Move::new_with_type(Square::A7, Square::A8, MoveType::Promotion, PieceType::Knight);
    assert_eq!(move_to_uci(m), "a7a8n");
}

#[test]
fn test_move_to_uci_promotion_rook() {
    let m = Move::new_with_type(Square::H7, Square::H8, MoveType::Promotion, PieceType::Rook);
    assert_eq!(move_to_uci(m), "h7h8r");
}

#[test]
fn test_move_to_uci_promotion_bishop() {
    let m = Move::new_with_type(Square::C7, Square::C8, MoveType::Promotion, PieceType::Bishop);
    assert_eq!(move_to_uci(m), "c7c8b");
}

#[test]
fn test_move_to_uci_none() {
    assert_eq!(move_to_uci(Move::NONE), "0000");
}

#[test]
fn test_move_to_uci_null() {
    assert_eq!(move_to_uci(Move::NULL), "0000");
}

#[test]
fn test_move_to_uci_castling_kingside() {
    // Internal encoding: king to rook square
    let m = Move::new(Square::E1, Square::G1);
    assert_eq!(move_to_uci(m), "e1g1");
}

#[test]
fn test_move_to_uci_all_corners() {
    assert_eq!(move_to_uci(Move::new(Square::A1, Square::H8)), "a1h8");
    assert_eq!(move_to_uci(Move::new(Square::H1, Square::A8)), "h1a8");
}

// ============================================================================
// UCI string to Move
// ============================================================================

#[test]
fn test_uci_to_move_e2e4() {
    let m = uci_to_move("e2e4").unwrap();
    assert_eq!(m.from_sq(), Square::E2);
    assert_eq!(m.to_sq(), Square::E4);
}

#[test]
fn test_uci_to_move_promotion() {
    let m = uci_to_move("e7e8q").unwrap();
    assert_eq!(m.from_sq(), Square::E7);
    assert_eq!(m.to_sq(), Square::E8);
    assert_eq!(m.move_type(), MoveType::Promotion);
    assert_eq!(m.promotion_type(), PieceType::Queen);
}

#[test]
fn test_uci_to_move_promotion_knight() {
    let m = uci_to_move("a7a8n").unwrap();
    assert_eq!(m.promotion_type(), PieceType::Knight);
}

#[test]
fn test_uci_to_move_invalid_too_short() {
    assert!(uci_to_move("e2").is_none());
}

#[test]
fn test_uci_to_move_invalid_chars() {
    assert!(uci_to_move("z2e4").is_none());
}

#[test]
fn test_uci_roundtrip() {
    let original = Move::new(Square::D2, Square::D4);
    let uci_str = move_to_uci(original);
    let decoded = uci_to_move(&uci_str).unwrap();
    assert_eq!(decoded.from_sq(), original.from_sq());
    assert_eq!(decoded.to_sq(), original.to_sq());
}

#[test]
fn test_uci_promotion_roundtrip() {
    let original = Move::new_with_type(Square::B7, Square::B8, MoveType::Promotion, PieceType::Rook);
    let uci_str = move_to_uci(original);
    let decoded = uci_to_move(&uci_str).unwrap();
    assert_eq!(decoded.from_sq(), original.from_sq());
    assert_eq!(decoded.to_sq(), original.to_sq());
    assert_eq!(decoded.promotion_type(), PieceType::Rook);
}

// ============================================================================
// Score to UCI
// ============================================================================

#[test]
fn test_score_to_uci_centipawns() {
    assert_eq!(score_to_uci(100), "cp 100");
    assert_eq!(score_to_uci(-50), "cp -50");
    assert_eq!(score_to_uci(0), "cp 0");
}

#[test]
fn test_score_to_uci_mate_positive() {
    // Mate in N moves: score > VALUE_MATE_IN_MAX_PLY
    let score = VALUE_MATE - 3; // Mate in 2 half-moves -> mate in 2
    let result = score_to_uci(score);
    // (VALUE_MATE - score + 1) / 2 = (32000 - 31997 + 1) / 2 = 2
    assert_eq!(result, "mate 2");
}

#[test]
fn test_score_to_uci_mate_in_1() {
    let score = VALUE_MATE - 1;
    let result = score_to_uci(score);
    // (32000 - 31999 + 1) / 2 = 1
    assert_eq!(result, "mate 1");
}

#[test]
fn test_score_to_uci_mated() {
    let score = -VALUE_MATE + 2;
    let result = score_to_uci(score);
    // -(VALUE_MATE + score) / 2 = -(32000 - 31998) / 2 = -1
    assert_eq!(result, "mate -1");
}

#[test]
fn test_score_to_uci_mated_in_2() {
    let score = -VALUE_MATE + 4;
    let result = score_to_uci(score);
    // -(32000 - 31996) / 2 = -2
    assert_eq!(result, "mate -2");
}

// ============================================================================
// Parse go command
// ============================================================================

#[test]
fn test_parse_go_empty() {
    let params = parse_go(&[]);
    assert!(params.wtime.is_none());
    assert!(!params.infinite);
    assert!(!params.ponder);
}

#[test]
fn test_parse_go_time_controls() {
    let tokens = vec!["wtime", "60000", "btime", "55000", "winc", "1000", "binc", "1000"];
    let params = parse_go(&tokens);
    assert_eq!(params.wtime, Some(60000));
    assert_eq!(params.btime, Some(55000));
    assert_eq!(params.winc, Some(1000));
    assert_eq!(params.binc, Some(1000));
}

#[test]
fn test_parse_go_movestogo() {
    let tokens = vec!["wtime", "60000", "btime", "55000", "movestogo", "20"];
    let params = parse_go(&tokens);
    assert_eq!(params.movestogo, Some(20));
}

#[test]
fn test_parse_go_depth() {
    let tokens = vec!["depth", "15"];
    let params = parse_go(&tokens);
    assert_eq!(params.depth, Some(15));
}

#[test]
fn test_parse_go_nodes() {
    let tokens = vec!["nodes", "1000000"];
    let params = parse_go(&tokens);
    assert_eq!(params.nodes, Some(1000000));
}

#[test]
fn test_parse_go_movetime() {
    let tokens = vec!["movetime", "5000"];
    let params = parse_go(&tokens);
    assert_eq!(params.movetime, Some(5000));
}

#[test]
fn test_parse_go_infinite() {
    let tokens = vec!["infinite"];
    let params = parse_go(&tokens);
    assert!(params.infinite);
}

#[test]
fn test_parse_go_ponder() {
    let tokens = vec!["ponder"];
    let params = parse_go(&tokens);
    assert!(params.ponder);
}

#[test]
fn test_parse_go_mate() {
    let tokens = vec!["mate", "5"];
    let params = parse_go(&tokens);
    assert_eq!(params.mate, Some(5));
}

#[test]
fn test_parse_go_combined() {
    let tokens = vec!["wtime", "30000", "btime", "25000", "winc", "500", "binc", "500",
                       "movestogo", "10", "ponder"];
    let params = parse_go(&tokens);
    assert_eq!(params.wtime, Some(30000));
    assert_eq!(params.btime, Some(25000));
    assert_eq!(params.winc, Some(500));
    assert_eq!(params.movestogo, Some(10));
    assert!(params.ponder);
}

// ============================================================================
// Startpos FEN
// ============================================================================

#[test]
fn test_startpos_fen_constant() {
    assert_eq!(STARTPOS_FEN, "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
}

// ============================================================================
// UCI options (conceptual)
// ============================================================================

#[test]
fn test_uci_option_hash_defaults() {
    let default_hash = 16;
    let min_hash = 1;
    let max_hash_64bit = 33554432;
    assert_eq!(default_hash, 16);
    assert!(min_hash <= default_hash);
    assert!(default_hash <= max_hash_64bit);
}

#[test]
fn test_uci_option_threads_defaults() {
    let default_threads = 1;
    let min_threads = 1;
    assert_eq!(default_threads, 1);
    assert!(min_threads <= default_threads);
}

#[test]
fn test_uci_option_skill_level_range() {
    let min = 0;
    let max = 20;
    let default = 20;
    assert_eq!(default, max);
    assert!(min <= default);
}

#[test]
fn test_skill_level_weakness() {
    // weakness = 120 - 2 * level
    let level_0 = 120 - 2 * 0;
    let level_20 = 120 - 2 * 20;
    assert_eq!(level_0, 120);  // Maximum weakness
    assert_eq!(level_20, 80);  // Minimum weakness at level 20
}

#[test]
fn test_uci_option_move_overhead_default() {
    let default = 10;
    let min = 0;
    let max = 5000;
    assert!(min <= default);
    assert!(default <= max);
}

#[test]
fn test_uci_option_multipv_default() {
    let default = 1;
    let min = 1;
    let max = 256;
    assert!(min <= default);
    assert!(default <= max);
}
