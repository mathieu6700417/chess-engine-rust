use chess_engine::bitboard;
use chess_engine::movegen;
use chess_engine::position::{self, Position};
use chess_engine::search::{self, SearchInfo};
use chess_engine::tt::TranspositionTable;
use chess_engine::types::*;
use chess_engine::uci::{move_to_uci, STARTPOS_FEN};
use chess_engine::zobrist::Zobrist;

fn find_move(pos: &Position, uci_str: &str) -> Option<Move> {
    let mut moves = MoveList::new();
    movegen::generate_legal(pos, &mut moves);
    for i in 0..moves.len() {
        if move_to_uci(moves[i].mv) == uci_str {
            return Some(moves[i].mv);
        }
    }
    None
}

fn replay(pos: &mut Position, moves: &str) {
    for uci_str in moves.split_whitespace() {
        let m = find_move(pos, uci_str)
            .unwrap_or_else(|| panic!("Move {} not found", uci_str));
        pos.do_move(m);
    }
}

/// Regression: king moved and returned, engine must not castle.
#[test]
fn test_no_castle_after_king_moved() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);

    let mut pos = Position::new();
    pos.set_fen(STARTPOS_FEN);

    // Game where Black king moved (Kxe7 then Ke8)
    replay(&mut pos, "e2e4 h7h6 b1c3 e7e6 g1f3 f8e7 d2d4 d7d5 f1b5 c7c6 \
        b5d3 d5e4 c3e4 b8d7 d1e2 g8f6 e4f6 e7f6 e1g1 c6c5 c2c3 c5d4 \
        c3d4 d8e7 a2a4 a7a5 b2b3 e7b4 c1a3 b4b3 f1b1 b3c3 b1c1 c3b3 \
        f3d2 b3d5 d2c4 f6e7 a3e7 e8e7 c4e3 d5c6 c1c6 b7c6 e2a2 a8b8 \
        a2a3 c6c5 d3b5 b8b5 a4b5 e7e8 d4c5");

    assert_eq!(pos.state().castling_rights.0, 0, "No castling rights should remain");

    let tt = TranspositionTable::new(16);
    let mut info = SearchInfo::new();
    info.depth_limit = 4;
    let result = search::iterative_deepening(&mut pos, &mut info, &tt, 0);
    let best = move_to_uci(result.best_move);
    assert!(best != "e8g8" && best != "e8c8", "Must not castle: got {}", best);
}

/// Regression: rook moved away and returned, that side's castling is lost.
#[test]
fn test_no_castle_after_rook_moved() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);

    let mut pos = Position::new();
    pos.set_fen(STARTPOS_FEN);

    // Black's a-rook moved from a8 to b8 then back to a8
    replay(&mut pos, "e2e4 h7h6 d2d4 e7e6 g1f3 d7d5 b1d2 g8f6 e4e5 f6d7 \
        f1d3 a7a6 b2b3 c7c5 e1g1 c5d4 h2h3 f8c5 d1e2 b8c6 a2a3 d8c7 \
        g2g3 a6a5 f1e1 b7b6 d2f1 c8b7 c1d2 a8b8 g3g4 b8a8 h3h4");

    // BLACK_OOO gone (rook left a8), BLACK_OO still valid
    let cr = pos.state().castling_rights;
    assert!(!cr.has(CastlingRights::BLACK_OOO), "BLACK_OOO should be gone");
    assert!(cr.has(CastlingRights::BLACK_OO), "BLACK_OO should remain");

    let mut moves = MoveList::new();
    movegen::generate_legal(&pos, &mut moves);
    assert!(!moves.as_slice().iter().any(|em| move_to_uci(em.mv) == "e8c8"), "O-O-O must not be legal");
}
