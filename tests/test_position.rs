use chess_engine::bitboard;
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
// FEN parsing - Starting position
// ============================================================================

#[test]
fn test_startpos_side_to_move() {
    setup();
    let mut pos = Position::new();
    pos.set_startpos();
    assert_eq!(pos.side_to_move, Color::White);
}

#[test]
fn test_startpos_piece_count() {
    setup();
    let mut pos = Position::new();
    pos.set_startpos();
    assert_eq!(pos.piece_count[Color::White as usize][PieceType::Pawn as usize], 8);
    assert_eq!(pos.piece_count[Color::White as usize][PieceType::Knight as usize], 2);
    assert_eq!(pos.piece_count[Color::White as usize][PieceType::Bishop as usize], 2);
    assert_eq!(pos.piece_count[Color::White as usize][PieceType::Rook as usize], 2);
    assert_eq!(pos.piece_count[Color::White as usize][PieceType::Queen as usize], 1);
    assert_eq!(pos.piece_count[Color::White as usize][PieceType::King as usize], 1);
    assert_eq!(pos.piece_count[Color::Black as usize][PieceType::Pawn as usize], 8);
}

#[test]
fn test_startpos_pieces_on_squares() {
    setup();
    let mut pos = Position::new();
    pos.set_startpos();
    assert_eq!(pos.piece_on(Square::E1), Piece::WhiteKing);
    assert_eq!(pos.piece_on(Square::D1), Piece::WhiteQueen);
    assert_eq!(pos.piece_on(Square::A1), Piece::WhiteRook);
    assert_eq!(pos.piece_on(Square::B1), Piece::WhiteKnight);
    assert_eq!(pos.piece_on(Square::C1), Piece::WhiteBishop);
    assert_eq!(pos.piece_on(Square::E8), Piece::BlackKing);
    assert_eq!(pos.piece_on(Square::D8), Piece::BlackQueen);
    assert_eq!(pos.piece_on(Square::E2), Piece::WhitePawn);
    assert_eq!(pos.piece_on(Square::E7), Piece::BlackPawn);
}

#[test]
fn test_startpos_empty_squares() {
    setup();
    let mut pos = Position::new();
    pos.set_startpos();
    assert_eq!(pos.piece_on(Square::E4), Piece::NoPiece);
    assert_eq!(pos.piece_on(Square::D5), Piece::NoPiece);
}

#[test]
fn test_startpos_castling_rights() {
    setup();
    let mut pos = Position::new();
    pos.set_startpos();
    assert_eq!(pos.state().castling_rights, CastlingRights::ALL);
}

#[test]
fn test_startpos_ep_square() {
    setup();
    let mut pos = Position::new();
    pos.set_startpos();
    assert_eq!(pos.state().ep_square, Square::None);
}

#[test]
fn test_startpos_bitboards() {
    setup();
    let mut pos = Position::new();
    pos.set_startpos();
    assert_eq!(bitboard::popcount(pos.pieces_by_color(Color::White)), 16);
    assert_eq!(bitboard::popcount(pos.pieces_by_color(Color::Black)), 16);
    assert_eq!(bitboard::popcount(pos.occupied()), 32);
    assert_eq!(bitboard::popcount(pos.pieces(Color::White, PieceType::Pawn)), 8);
}

#[test]
fn test_startpos_king_squares() {
    setup();
    let mut pos = Position::new();
    pos.set_startpos();
    assert_eq!(pos.king_square(Color::White), Square::E1);
    assert_eq!(pos.king_square(Color::Black), Square::E8);
}

// ============================================================================
// FEN parsing - Custom positions
// ============================================================================

#[test]
fn test_fen_black_to_move() {
    setup();
    let mut pos = Position::new();
    pos.set_fen("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1");
    assert_eq!(pos.side_to_move, Color::Black);
}

#[test]
fn test_fen_ep_square() {
    setup();
    let mut pos = Position::new();
    pos.set_fen("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1");
    assert_eq!(pos.state().ep_square, Square::E3);
}

#[test]
fn test_fen_partial_castling() {
    setup();
    let mut pos = Position::new();
    pos.set_fen("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R3K2R w Kq - 0 1");
    assert!(pos.state().castling_rights.has(CastlingRights::WHITE_OO));
    assert!(!pos.state().castling_rights.has(CastlingRights::WHITE_OOO));
    assert!(!pos.state().castling_rights.has(CastlingRights::BLACK_OO));
    assert!(pos.state().castling_rights.has(CastlingRights::BLACK_OOO));
}

#[test]
fn test_fen_no_castling() {
    setup();
    let mut pos = Position::new();
    pos.set_fen("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R3K2R w - - 0 1");
    assert_eq!(pos.state().castling_rights, CastlingRights::NONE);
}

#[test]
fn test_fen_rule50() {
    setup();
    let mut pos = Position::new();
    pos.set_fen("8/8/8/8/8/8/8/4K2k w - - 42 100");
    assert_eq!(pos.state().rule50, 42);
}

#[test]
fn test_fen_game_ply() {
    setup();
    let mut pos = Position::new();
    pos.set_fen("8/8/8/8/8/8/8/4K2k b - - 0 50");
    // game_ply = 2 * (50 - 1) + 1 (black) = 99
    assert_eq!(pos.game_ply, 99);
}

#[test]
fn test_fen_empty_board() {
    setup();
    let mut pos = Position::new();
    pos.set_fen("4k3/8/8/8/8/8/8/4K3 w - - 0 1");
    assert_eq!(bitboard::popcount(pos.occupied()), 2);
    assert_eq!(pos.piece_on(Square::E1), Piece::WhiteKing);
    assert_eq!(pos.piece_on(Square::E8), Piece::BlackKing);
}

// ============================================================================
// Piece manipulation
// ============================================================================

#[test]
fn test_put_piece() {
    setup();
    let mut pos = Position::new();
    pos.put_piece(Piece::WhitePawn, Square::E4);
    assert_eq!(pos.piece_on(Square::E4), Piece::WhitePawn);
    assert!(pos.pieces(Color::White, PieceType::Pawn) & bitboard::square_bb(Square::E4) != 0);
    assert_eq!(pos.piece_count[Color::White as usize][PieceType::Pawn as usize], 1);
}

#[test]
fn test_remove_piece() {
    setup();
    let mut pos = Position::new();
    pos.put_piece(Piece::WhitePawn, Square::E4);
    pos.remove_piece(Square::E4);
    assert_eq!(pos.piece_on(Square::E4), Piece::NoPiece);
    assert!(pos.pieces(Color::White, PieceType::Pawn) & bitboard::square_bb(Square::E4) == 0);
    assert_eq!(pos.piece_count[Color::White as usize][PieceType::Pawn as usize], 0);
}

#[test]
fn test_move_piece() {
    setup();
    let mut pos = Position::new();
    pos.put_piece(Piece::WhiteKnight, Square::G1);
    pos.move_piece(Square::G1, Square::F3);
    assert_eq!(pos.piece_on(Square::G1), Piece::NoPiece);
    assert_eq!(pos.piece_on(Square::F3), Piece::WhiteKnight);
    assert_eq!(pos.piece_count[Color::White as usize][PieceType::Knight as usize], 1);
}

// ============================================================================
// Zobrist key consistency
// ============================================================================

#[test]
fn test_startpos_key_nonzero() {
    setup();
    let mut pos = Position::new();
    pos.set_startpos();
    assert_ne!(pos.state().key, 0);
}

#[test]
fn test_same_position_same_key() {
    setup();
    let mut pos1 = Position::new();
    let mut pos2 = Position::new();
    pos1.set_startpos();
    pos2.set_startpos();
    assert_eq!(pos1.state().key, pos2.state().key);
}

#[test]
fn test_different_position_different_key() {
    setup();
    let mut pos1 = Position::new();
    let mut pos2 = Position::new();
    pos1.set_startpos();
    pos2.set_fen("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1");
    assert_ne!(pos1.state().key, pos2.state().key);
}

#[test]
fn test_key_changes_with_side_to_move() {
    setup();
    let mut pos1 = Position::new();
    let mut pos2 = Position::new();
    pos1.set_fen("4k3/8/8/8/8/8/8/4K3 w - - 0 1");
    pos2.set_fen("4k3/8/8/8/8/8/8/4K3 b - - 0 1");
    assert_ne!(pos1.state().key, pos2.state().key);
}

// ============================================================================
// Attackers
// ============================================================================

#[test]
fn test_attackers_to_startpos() {
    setup();
    let mut pos = Position::new();
    pos.set_startpos();
    let occ = pos.occupied();

    // E3 is attacked by white pawn on D2 and F2
    let attackers = pos.attackers_to(Square::E3, occ);
    assert!(attackers & bitboard::square_bb(Square::D2) != 0);
    assert!(attackers & bitboard::square_bb(Square::F2) != 0);
}

#[test]
fn test_attackers_to_knight() {
    setup();
    let mut pos = Position::new();
    pos.put_piece(Piece::WhiteKnight, Square::E4);
    pos.put_piece(Piece::WhiteKing, Square::A1);
    pos.put_piece(Piece::BlackKing, Square::H8);
    let occ = pos.occupied();

    // F6 should be attacked by knight on E4
    let attackers = pos.attackers_to(Square::F6, occ);
    assert!(attackers & bitboard::square_bb(Square::E4) != 0);
}

#[test]
fn test_attackers_to_bishop() {
    setup();
    let mut pos = Position::new();
    pos.put_piece(Piece::WhiteBishop, Square::C1);
    pos.put_piece(Piece::WhiteKing, Square::A1);
    pos.put_piece(Piece::BlackKing, Square::H8);
    let occ = pos.occupied();

    // F4 should be attacked by bishop on C1
    let attackers = pos.attackers_to(Square::F4, occ);
    assert!(attackers & bitboard::square_bb(Square::C1) != 0);
}

#[test]
fn test_attackers_blocked_by_piece() {
    setup();
    let mut pos = Position::new();
    pos.put_piece(Piece::WhiteRook, Square::A1);
    pos.put_piece(Piece::WhitePawn, Square::A3);
    pos.put_piece(Piece::WhiteKing, Square::E1);
    pos.put_piece(Piece::BlackKing, Square::E8);
    let occ = pos.occupied();

    // A5 should NOT be attacked by rook on A1 (blocked by pawn on A3)
    let attackers = pos.attackers_to(Square::A5, occ);
    assert!(attackers & bitboard::square_bb(Square::A1) == 0);
}

// ============================================================================
// Static Exchange Evaluation (SEE)
// ============================================================================

#[test]
fn test_see_winning_capture() {
    setup();
    let mut pos = Position::new();
    // White pawn captures black queen
    pos.put_piece(Piece::WhitePawn, Square::D4);
    pos.put_piece(Piece::BlackQueen, Square::E5);
    pos.put_piece(Piece::WhiteKing, Square::A1);
    pos.put_piece(Piece::BlackKing, Square::H8);
    pos.side_to_move = Color::White;

    let m = Move::new(Square::D4, Square::E5);
    // Pawn captures queen: gain = 2538, threshold 0 -> true
    assert!(pos.see_ge(m, 0));
    // Even with high threshold
    assert!(pos.see_ge(m, 2000));
}

#[test]
fn test_see_losing_capture() {
    setup();
    let mut pos = Position::new();
    // White queen captures defended black pawn
    pos.put_piece(Piece::WhiteQueen, Square::D4);
    pos.put_piece(Piece::BlackPawn, Square::E5);
    pos.put_piece(Piece::BlackPawn, Square::D6); // Defends e5
    pos.put_piece(Piece::WhiteKing, Square::A1);
    pos.put_piece(Piece::BlackKing, Square::H8);
    pos.side_to_move = Color::White;

    let m = Move::new(Square::D4, Square::E5);
    // Queen captures pawn but pawn recaptures: gain = 208 - 2538 < 0
    assert!(!pos.see_ge(m, 0));
}

#[test]
fn test_see_equal_exchange() {
    setup();
    let mut pos = Position::new();
    pos.put_piece(Piece::WhiteKnight, Square::C3);
    pos.put_piece(Piece::BlackKnight, Square::D5);
    pos.put_piece(Piece::WhiteKing, Square::A1);
    pos.put_piece(Piece::BlackKing, Square::H8);
    pos.side_to_move = Color::White;

    let m = Move::new(Square::C3, Square::D5);
    // Knight takes knight, undefended: gain = 781
    assert!(pos.see_ge(m, 0));
    assert!(pos.see_ge(m, 700));
}

#[test]
fn test_see_threshold() {
    setup();
    let mut pos = Position::new();
    pos.put_piece(Piece::WhitePawn, Square::E4);
    pos.put_piece(Piece::BlackPawn, Square::D5);
    pos.put_piece(Piece::WhiteKing, Square::A1);
    pos.put_piece(Piece::BlackKing, Square::H8);
    pos.side_to_move = Color::White;

    let m = Move::new(Square::E4, Square::D5);
    // Pawn captures undefended pawn: gain = 208
    assert!(pos.see_ge(m, 0));
    assert!(pos.see_ge(m, 200));
    assert!(!pos.see_ge(m, 300));
}

// ============================================================================
// Position query functions
// ============================================================================

#[test]
fn test_not_in_check_startpos() {
    setup();
    let mut pos = Position::new();
    pos.set_startpos();
    assert!(!pos.in_check());
}

#[test]
fn test_occupied_count() {
    setup();
    let mut pos = Position::new();
    pos.set_startpos();
    assert_eq!(bitboard::popcount(pos.occupied()), 32);
    assert_eq!(bitboard::popcount(pos.empty()), 32);
}

#[test]
fn test_pieces_by_type() {
    setup();
    let mut pos = Position::new();
    pos.set_startpos();
    // 16 pawns total
    assert_eq!(bitboard::popcount(pos.pieces_by_type(PieceType::Pawn)), 16);
    // 4 knights total
    assert_eq!(bitboard::popcount(pos.pieces_by_type(PieceType::Knight)), 4);
    // 2 kings
    assert_eq!(bitboard::popcount(pos.pieces_by_type(PieceType::King)), 2);
}
