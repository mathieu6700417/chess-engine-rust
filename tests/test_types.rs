use chess_engine::types::*;

// ============================================================================
// Score encoding (mg/eg in single i32)
// ============================================================================

#[test]
fn test_make_score_zero() {
    let s = make_score(0, 0);
    assert_eq!(mg_value(s), 0);
    assert_eq!(eg_value(s), 0);
}

#[test]
fn test_make_score_positive() {
    let s = make_score(100, 200);
    assert_eq!(mg_value(s), 100);
    assert_eq!(eg_value(s), 200);
}

#[test]
fn test_make_score_negative() {
    let s = make_score(-50, -75);
    assert_eq!(mg_value(s), -50);
    assert_eq!(eg_value(s), -75);
}

#[test]
fn test_make_score_mixed_signs() {
    let s = make_score(-100, 200);
    assert_eq!(mg_value(s), -100);
    assert_eq!(eg_value(s), 200);

    let s2 = make_score(100, -200);
    assert_eq!(mg_value(s2), 100);
    assert_eq!(eg_value(s2), -200);
}

#[test]
fn test_score_addition_preserves_both_components() {
    let a = make_score(100, 200);
    let b = make_score(50, 30);
    let sum = a + b;
    assert_eq!(mg_value(sum), 150);
    assert_eq!(eg_value(sum), 230);
}

#[test]
fn test_score_subtraction_preserves_both_components() {
    let a = make_score(100, 200);
    let b = make_score(50, 30);
    let diff = a - b;
    assert_eq!(mg_value(diff), 50);
    assert_eq!(eg_value(diff), 170);
}

#[test]
fn test_score_negation() {
    let s = make_score(100, 200);
    let neg = make_score(0, 0) - s;
    assert_eq!(mg_value(neg), -100);
    assert_eq!(eg_value(neg), -200);
}

#[test]
fn test_score_extreme_values() {
    let s = make_score(i16::MAX, i16::MIN);
    assert_eq!(mg_value(s), i16::MAX);
    assert_eq!(eg_value(s), i16::MIN);
}

// ============================================================================
// Piece values
// ============================================================================

#[test]
fn test_piece_values_mg() {
    assert_eq!(PIECE_VALUE_MG[PieceType::Pawn as usize], 124);
    assert_eq!(PIECE_VALUE_MG[PieceType::Knight as usize], 781);
    assert_eq!(PIECE_VALUE_MG[PieceType::Bishop as usize], 825);
    assert_eq!(PIECE_VALUE_MG[PieceType::Rook as usize], 1276);
    assert_eq!(PIECE_VALUE_MG[PieceType::Queen as usize], 2538);
}

#[test]
fn test_piece_values_eg() {
    assert_eq!(PIECE_VALUE_EG[PieceType::Pawn as usize], 206);
    assert_eq!(PIECE_VALUE_EG[PieceType::Knight as usize], 854);
    assert_eq!(PIECE_VALUE_EG[PieceType::Bishop as usize], 915);
    assert_eq!(PIECE_VALUE_EG[PieceType::Rook as usize], 1380);
    assert_eq!(PIECE_VALUE_EG[PieceType::Queen as usize], 2682);
}

// ============================================================================
// Square operations
// ============================================================================

#[test]
fn test_square_a1_is_zero() {
    assert_eq!(Square::A1 as u8, 0);
}

#[test]
fn test_square_h8_is_63() {
    assert_eq!(Square::H8 as u8, 63);
}

#[test]
fn test_square_file() {
    assert_eq!(Square::A1.file(), 0);
    assert_eq!(Square::H1.file(), 7);
    assert_eq!(Square::E4.file(), 4);
}

#[test]
fn test_square_rank() {
    assert_eq!(Square::A1.rank(), 0);
    assert_eq!(Square::A8.rank(), 7);
    assert_eq!(Square::E4.rank(), 3);
}

#[test]
fn test_square_make() {
    assert_eq!(Square::make(0, 0), Square::A1);
    assert_eq!(Square::make(7, 7), Square::H8);
    assert_eq!(Square::make(4, 3), Square::E4);
}

#[test]
fn test_square_flip_rank() {
    assert_eq!(Square::A1.flip_rank(), Square::A8);
    assert_eq!(Square::E4.flip_rank(), Square::E5);
    assert_eq!(Square::H8.flip_rank(), Square::H1);
}

#[test]
fn test_square_relative_rank_white() {
    assert_eq!(Square::A1.relative_rank(Color::White), 0);
    assert_eq!(Square::A8.relative_rank(Color::White), 7);
}

#[test]
fn test_square_relative_rank_black() {
    assert_eq!(Square::A1.relative_rank(Color::Black), 7);
    assert_eq!(Square::A8.relative_rank(Color::Black), 0);
}

// ============================================================================
// Distance functions
// ============================================================================

#[test]
fn test_edge_distance() {
    assert_eq!(edge_distance(0), 0); // a-file
    assert_eq!(edge_distance(1), 1); // b-file
    assert_eq!(edge_distance(2), 2); // c-file
    assert_eq!(edge_distance(3), 3); // d-file
    assert_eq!(edge_distance(4), 3); // e-file
    assert_eq!(edge_distance(5), 2); // f-file
    assert_eq!(edge_distance(6), 1); // g-file
    assert_eq!(edge_distance(7), 0); // h-file
}

#[test]
fn test_file_distance() {
    assert_eq!(file_distance(Square::A1, Square::H1), 7);
    assert_eq!(file_distance(Square::E4, Square::E4), 0);
    assert_eq!(file_distance(Square::C3, Square::F6), 3);
}

#[test]
fn test_rank_distance() {
    assert_eq!(rank_distance(Square::A1, Square::A8), 7);
    assert_eq!(rank_distance(Square::E4, Square::E4), 0);
    assert_eq!(rank_distance(Square::C3, Square::C6), 3);
}

#[test]
fn test_square_distance_chebyshev() {
    // Chebyshev distance = max of file and rank distances (king distance)
    assert_eq!(square_distance(Square::A1, Square::H8), 7);
    assert_eq!(square_distance(Square::E4, Square::E4), 0);
    assert_eq!(square_distance(Square::E4, Square::F5), 1);
    assert_eq!(square_distance(Square::A1, Square::B3), 2);
}

// ============================================================================
// Color
// ============================================================================

#[test]
fn test_color_opposite() {
    assert_eq!(Color::White.opposite(), Color::Black);
    assert_eq!(Color::Black.opposite(), Color::White);
}

// ============================================================================
// Piece
// ============================================================================

#[test]
fn test_piece_type_extraction() {
    assert_eq!(Piece::WhitePawn.piece_type(), PieceType::Pawn);
    assert_eq!(Piece::BlackQueen.piece_type(), PieceType::Queen);
    assert_eq!(Piece::WhiteKing.piece_type(), PieceType::King);
    assert_eq!(Piece::NoPiece.piece_type(), PieceType::NoPieceType);
}

#[test]
fn test_piece_color_extraction() {
    assert_eq!(Piece::WhitePawn.color(), Color::White);
    assert_eq!(Piece::BlackPawn.color(), Color::Black);
    assert_eq!(Piece::WhiteKing.color(), Color::White);
    assert_eq!(Piece::BlackKing.color(), Color::Black);
}

#[test]
fn test_piece_make() {
    assert_eq!(Piece::make(Color::White, PieceType::Pawn), Piece::WhitePawn);
    assert_eq!(Piece::make(Color::Black, PieceType::Queen), Piece::BlackQueen);
    assert_eq!(Piece::make(Color::White, PieceType::King), Piece::WhiteKing);
}

// ============================================================================
// Move encoding
// ============================================================================

#[test]
fn test_move_none() {
    assert_eq!(Move::NONE.raw(), 0);
}

#[test]
fn test_move_encode_decode() {
    let m = Move::new(Square::E2, Square::E4);
    assert_eq!(m.from_sq(), Square::E2);
    assert_eq!(m.to_sq(), Square::E4);
    assert_eq!(m.move_type(), MoveType::Normal);
}

#[test]
fn test_move_promotion() {
    let m = Move::new_with_type(Square::E7, Square::E8, MoveType::Promotion, PieceType::Queen);
    assert_eq!(m.from_sq(), Square::E7);
    assert_eq!(m.to_sq(), Square::E8);
    assert_eq!(m.move_type(), MoveType::Promotion);
    assert_eq!(m.promotion_type(), PieceType::Queen);
}

#[test]
fn test_move_promotion_knight() {
    let m = Move::new_with_type(Square::A7, Square::A8, MoveType::Promotion, PieceType::Knight);
    assert_eq!(m.promotion_type(), PieceType::Knight);
}

#[test]
fn test_move_promotion_rook() {
    let m = Move::new_with_type(Square::A7, Square::A8, MoveType::Promotion, PieceType::Rook);
    assert_eq!(m.promotion_type(), PieceType::Rook);
}

#[test]
fn test_move_promotion_bishop() {
    let m = Move::new_with_type(Square::A7, Square::A8, MoveType::Promotion, PieceType::Bishop);
    assert_eq!(m.promotion_type(), PieceType::Bishop);
}

#[test]
fn test_move_castling_type() {
    let m = Move::new_with_type(Square::E1, Square::H1, MoveType::Castling, PieceType::Knight);
    assert_eq!(m.move_type(), MoveType::Castling);
    assert_eq!(m.from_sq(), Square::E1);
    assert_eq!(m.to_sq(), Square::H1);
}

#[test]
fn test_move_en_passant_type() {
    let m = Move::new_with_type(Square::E5, Square::D6, MoveType::EnPassant, PieceType::Knight);
    assert_eq!(m.move_type(), MoveType::EnPassant);
}

#[test]
fn test_move_is_ok() {
    assert!(!Move::NONE.is_ok()); // from == to == A1
    assert!(Move::new(Square::E2, Square::E4).is_ok());
}

// ============================================================================
// Castling rights
// ============================================================================

#[test]
fn test_castling_rights_none() {
    assert!(!CastlingRights::NONE.has(CastlingRights::WHITE_OO));
    assert!(!CastlingRights::NONE.has(CastlingRights::ALL));
}

#[test]
fn test_castling_rights_all() {
    assert!(CastlingRights::ALL.has(CastlingRights::WHITE_OO));
    assert!(CastlingRights::ALL.has(CastlingRights::WHITE_OOO));
    assert!(CastlingRights::ALL.has(CastlingRights::BLACK_OO));
    assert!(CastlingRights::ALL.has(CastlingRights::BLACK_OOO));
}

#[test]
fn test_castling_rights_individual() {
    let cr = CastlingRights::WHITE_BOTH;
    assert!(cr.has(CastlingRights::WHITE_OO));
    assert!(cr.has(CastlingRights::WHITE_OOO));
    assert!(!cr.has(CastlingRights::BLACK_OO));
}

// ============================================================================
// Bound
// ============================================================================

#[test]
fn test_bound_values() {
    assert_eq!(Bound::None as u8, 0);
    assert_eq!(Bound::Upper as u8, 1);
    assert_eq!(Bound::Lower as u8, 2);
    assert_eq!(Bound::Exact as u8, 3);
}

// ============================================================================
// Value constants
// ============================================================================

#[test]
fn test_value_constants_ordering() {
    assert!(VALUE_MATED_IN_MAX_PLY < VALUE_DRAW);
    assert!(VALUE_DRAW < VALUE_MATE_IN_MAX_PLY);
    assert!(VALUE_MATE_IN_MAX_PLY < VALUE_MATE);
    assert!(VALUE_MATE < VALUE_INFINITE);
    assert!(VALUE_INFINITE < VALUE_NONE);
}

#[test]
fn test_value_tb() {
    assert_eq!(VALUE_TB, VALUE_MATE_IN_MAX_PLY - 1);
}

#[test]
fn test_max_ply() {
    assert_eq!(MAX_PLY, 246);
}
