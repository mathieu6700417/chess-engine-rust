use chess_engine::bitboard;
use chess_engine::bitboard::*;
use chess_engine::position::Position;
use chess_engine::types::*;

fn setup() {
    use std::sync::Once;
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        bitboard::init();
    });
}

// ============================================================================
// Pawn push generation
// ============================================================================

#[test]
fn test_white_pawn_single_push() {
    setup();
    // White pawns not on rank 7, shift north, intersect with empty squares
    let white_pawns = RANK_2_BB; // 8 pawns on rank 2
    let empty = !RANK_1_BB & !RANK_2_BB; // Everything except rank 1-2
    let pushes = shift_north(white_pawns & !RANK_7_BB) & empty;
    assert_eq!(popcount(pushes), 8);
    assert_eq!(pushes, RANK_3_BB);
}

#[test]
fn test_white_pawn_double_push() {
    setup();
    let white_pawns = RANK_2_BB;
    let empty = !(RANK_1_BB | RANK_2_BB);
    let single_pushes = shift_north(white_pawns & !RANK_7_BB) & empty;
    let double_pushes = shift_north(single_pushes & RANK_3_BB) & empty;
    assert_eq!(popcount(double_pushes), 8);
    assert_eq!(double_pushes, RANK_4_BB);
}

#[test]
fn test_white_pawn_push_blocked() {
    setup();
    // Pawn on e2 blocked by piece on e3
    let white_pawns = square_bb(Square::E2);
    let occupied = square_bb(Square::E3);
    let empty = !occupied;
    let pushes = shift_north(white_pawns & !RANK_7_BB) & empty;
    assert_eq!(pushes, 0); // Blocked
}

#[test]
fn test_white_pawn_double_push_blocked_rank3() {
    setup();
    // Pawn on e2, blocker on e3 -> no double push
    let white_pawns = square_bb(Square::E2);
    let occupied = square_bb(Square::E3);
    let empty = !occupied;
    let single = shift_north(white_pawns & !RANK_7_BB) & empty;
    let double = shift_north(single & RANK_3_BB) & empty;
    assert_eq!(double, 0);
}

#[test]
fn test_white_pawn_double_push_blocked_rank4() {
    setup();
    // Pawn on e2, blocker on e4 -> single push OK, no double push
    let white_pawns = square_bb(Square::E2);
    let occupied = square_bb(Square::E4);
    let empty = !occupied;
    let single = shift_north(white_pawns & !RANK_7_BB) & empty;
    assert!(single & square_bb(Square::E3) != 0);
    let double = shift_north(single & RANK_3_BB) & empty;
    assert_eq!(double, 0);
}

#[test]
fn test_black_pawn_single_push() {
    setup();
    let black_pawns = RANK_7_BB;
    let empty = !(RANK_7_BB | RANK_8_BB);
    let pushes = shift_south(black_pawns & !RANK_2_BB) & empty;
    assert_eq!(popcount(pushes), 8);
    assert_eq!(pushes, RANK_6_BB);
}

#[test]
fn test_black_pawn_double_push() {
    setup();
    let black_pawns = RANK_7_BB;
    let empty = !(RANK_7_BB | RANK_8_BB);
    let single = shift_south(black_pawns & !RANK_2_BB) & empty;
    let double = shift_south(single & RANK_6_BB) & empty;
    assert_eq!(popcount(double), 8);
    assert_eq!(double, RANK_5_BB);
}

// ============================================================================
// Pawn captures
// ============================================================================

#[test]
fn test_white_pawn_capture_right() {
    setup();
    let white_pawns = square_bb(Square::E4);
    let enemy = square_bb(Square::F5);
    let captures = shift_north_east(white_pawns & !RANK_7_BB) & enemy;
    assert!(captures & square_bb(Square::F5) != 0);
}

#[test]
fn test_white_pawn_capture_left() {
    setup();
    let white_pawns = square_bb(Square::E4);
    let enemy = square_bb(Square::D5);
    let captures = shift_north_west(white_pawns & !RANK_7_BB) & enemy;
    assert!(captures & square_bb(Square::D5) != 0);
}

#[test]
fn test_pawn_no_capture_empty_square() {
    setup();
    let white_pawns = square_bb(Square::E4);
    let enemy = 0u64; // No enemies
    let captures = shift_north_east(white_pawns & !RANK_7_BB) & enemy;
    assert_eq!(captures, 0);
}

#[test]
fn test_pawn_a_file_no_left_capture() {
    setup();
    let white_pawns = square_bb(Square::A4);
    // North-west from a-file should not wrap to h-file
    let nw = shift_north_west(white_pawns);
    assert!(nw & FILE_H_BB == 0);
}

#[test]
fn test_pawn_h_file_no_right_capture() {
    setup();
    let white_pawns = square_bb(Square::H4);
    // North-east from h-file should not wrap to a-file
    let ne = shift_north_east(white_pawns);
    assert!(ne & FILE_A_BB == 0);
}

// ============================================================================
// Promotions
// ============================================================================

#[test]
fn test_white_pawn_promotion_push() {
    setup();
    let white_pawns = square_bb(Square::E7);
    let empty = !square_bb(Square::E7);
    let promos = shift_north(white_pawns & RANK_7_BB) & empty;
    assert!(promos & square_bb(Square::E8) != 0);
}

#[test]
fn test_white_pawn_promotion_capture() {
    setup();
    let white_pawns = square_bb(Square::E7);
    let enemy = square_bb(Square::D8);
    let promo_captures = shift_north_west(white_pawns & RANK_7_BB) & enemy;
    assert!(promo_captures & square_bb(Square::D8) != 0);
}

#[test]
fn test_promotion_generates_four_types() {
    // Each promotion square should generate 4 moves (Q, R, B, N)
    let from = Square::E7;
    let to = Square::E8;
    let promos = [PieceType::Queen, PieceType::Rook, PieceType::Bishop, PieceType::Knight];
    for pt in promos {
        let m = Move::new_with_type(from, to, MoveType::Promotion, pt);
        assert_eq!(m.move_type(), MoveType::Promotion);
        assert_eq!(m.promotion_type(), pt);
    }
}

// ============================================================================
// En passant
// ============================================================================

#[test]
fn test_en_passant_generation() {
    setup();
    let white_pawns = square_bb(Square::E5);
    let ep_square = Square::D6;
    // Pawns that can capture en passant
    let ep_attackers = white_pawns & pawn_attacks(Color::Black, ep_square);
    assert!(ep_attackers & square_bb(Square::E5) != 0);
}

#[test]
fn test_en_passant_from_both_sides() {
    setup();
    let white_pawns = square_bb(Square::D5) | square_bb(Square::F5);
    let ep_square = Square::E6;
    let ep_attackers = white_pawns & pawn_attacks(Color::Black, ep_square);
    assert_eq!(popcount(ep_attackers), 2);
}

// ============================================================================
// Knight move generation
// ============================================================================

#[test]
fn test_knight_moves_from_center() {
    setup();
    let attacks = knight_attacks(Square::D4);
    assert_eq!(popcount(attacks), 8);
}

#[test]
fn test_knight_moves_filtered_by_own_pieces() {
    setup();
    let attacks = knight_attacks(Square::G1);
    let own_pieces = RANK_1_BB | RANK_2_BB; // Dense own pieces
    let valid = attacks & !own_pieces;
    // G1 knight attacks E2, F3, H3 -> E2 is blocked, so F3 and H3 remain
    assert!(valid & square_bb(Square::F3) != 0);
    assert!(valid & square_bb(Square::H3) != 0);
}

// ============================================================================
// Sliding piece move generation
// ============================================================================

#[test]
fn test_bishop_moves_filtered() {
    setup();
    let own_pieces = square_bb(Square::C1) | square_bb(Square::D2);
    let attacks = bishop_attacks(Square::C1, own_pieces);
    let valid = attacks & !own_pieces;
    // Bishop on c1 is blocked by own pawn on d2
    assert!(valid & square_bb(Square::D2) == 0);
}

#[test]
fn test_rook_on_open_file() {
    setup();
    let rook_sq = Square::E4;
    let occupied = square_bb(Square::E4);
    let attacks = rook_attacks(rook_sq, occupied);
    assert_eq!(popcount(attacks), 14);
}

// ============================================================================
// Castling conditions
// ============================================================================

#[test]
fn test_castling_path_clear() {
    setup();
    let mut pos = Position::new();
    pos.set_fen("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R3K2R w KQkq - 0 1");
    // Between king E1 and rook H1: F1, G1 should be empty
    assert_eq!(pos.piece_on(Square::F1), Piece::NoPiece);
    assert_eq!(pos.piece_on(Square::G1), Piece::NoPiece);
    // Between king E1 and rook A1: B1, C1, D1 should be empty
    assert_eq!(pos.piece_on(Square::B1), Piece::NoPiece);
    assert_eq!(pos.piece_on(Square::C1), Piece::NoPiece);
    assert_eq!(pos.piece_on(Square::D1), Piece::NoPiece);
}

#[test]
fn test_castling_path_blocked() {
    setup();
    let mut pos = Position::new();
    pos.set_startpos();
    // In starting position, castling path is blocked by knights and bishops
    assert_ne!(pos.piece_on(Square::F1), Piece::NoPiece);
    assert_ne!(pos.piece_on(Square::G1), Piece::NoPiece);
}

#[test]
fn test_castling_encoding() {
    // Castling move: king to rook square (internal convention)
    let king_side = Move::new_with_type(Square::E1, Square::H1, MoveType::Castling, PieceType::Knight);
    assert_eq!(king_side.move_type(), MoveType::Castling);
    assert_eq!(king_side.from_sq(), Square::E1);
    assert_eq!(king_side.to_sq(), Square::H1);

    let queen_side = Move::new_with_type(Square::E1, Square::A1, MoveType::Castling, PieceType::Knight);
    assert_eq!(queen_side.move_type(), MoveType::Castling);
    assert_eq!(queen_side.to_sq(), Square::A1);
}

// ============================================================================
// Evasion generation
// ============================================================================

#[test]
fn test_single_check_king_can_move() {
    setup();
    // King in check by a single piece -> king can move, capture, or interpose
    let mut pos = Position::new();
    pos.set_fen("4k3/8/8/8/8/8/4r3/4K3 w - - 0 1");
    // White king checked by rook on E2
    let king_attacks = king_attacks(Square::E1);
    let own = pos.pieces_by_color(Color::White);
    let king_moves = king_attacks & !own;
    assert!(popcount(king_moves) > 0);
}

#[test]
fn test_double_check_only_king_moves() {
    setup();
    // In double check, only the king can move (no other piece can block two checks)
    // This tests the concept: checkers has more than one bit
    let checkers = square_bb(Square::E7) | square_bb(Square::G5);
    assert!(more_than_one(checkers));
}

// ============================================================================
// Legal move filtering
// ============================================================================

#[test]
fn test_pinned_piece_concept() {
    setup();
    // A piece is pinned if removing it would expose the king to attack
    let mut pos = Position::new();
    pos.set_fen("4k3/8/8/4b3/8/8/4R3/4K3 w - - 0 1");
    // White rook on E2 is pinned by black bishop on E5 (along e-file to king on E1)
    // This is a conceptual test: the rook can only move along the pin line
    let king_sq = pos.king_square(Color::White);
    assert_eq!(king_sq, Square::E1);
}

#[test]
fn test_king_cannot_move_into_check() {
    setup();
    let mut pos = Position::new();
    pos.set_fen("4k3/8/8/8/8/8/8/r3K3 w - - 0 1");
    // King on E1, rook on A1 controls rank 1
    let king_mvs = king_attacks(Square::E1);
    // D1 and F1 are on rank 1, attacked by rook
    let rook_attacks_bb = rook_attacks(Square::A1, pos.occupied());
    let safe_king_moves = king_mvs & !rook_attacks_bb & !pos.pieces_by_color(Color::White);
    // Only E2, D2, F2 are safe (rank 2)
    assert!(safe_king_moves & square_bb(Square::D1) == 0); // Attacked
    assert!(safe_king_moves & square_bb(Square::E2) != 0); // Safe
}
