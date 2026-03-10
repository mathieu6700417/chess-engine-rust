use chess_engine::bitboard;
use chess_engine::position::{self, Position};
use chess_engine::search::{self, SearchInfo};
use chess_engine::tt::TranspositionTable;
use chess_engine::uci::move_to_uci;
use chess_engine::zobrist::Zobrist;
use chess_engine::types::*;

#[test]
fn test_nf7_mate_after_qg6_fxg6() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);

    // WAC.001 after Qg6 fxg6 - White to move, should find Nef7#
    let mut pos = Position::new();
    pos.set_fen("2rr3k/pp3pp1/1nnqbN1p/3pN3/2pP4/2P3Q1/PPB4P/R4RK1 w - - 0 1");
    
    // Play Qg6
    let qg6 = Move::new(Square::G3, Square::G6);
    pos.do_move(qg6);
    
    // Play fxg6
    let fxg6 = Move::new(Square::F7, Square::G6);
    pos.do_move(fxg6);
    
    eprintln!("Position after Qg6 fxg6 (White to move):");
    eprintln!("In check: {}", pos.in_check());
    
    // Search at depth 4
    let tt = TranspositionTable::new(16);
    let mut info = SearchInfo::new();
    info.depth_limit = 4;
    let result = search::iterative_deepening(&mut pos, &mut info, &tt, 0);
    let best = move_to_uci(result.best_move);
    eprintln!("Best move: {} score: {}", best, result.score);
    
    // Should find a mate in 1 (either Ne5xg6# or Ne5-f7#)
    assert!(best == "e5f7" || best == "e5g6", "Should find mate: got {}", best);
    assert!(result.score >= 31000, "Score should be mate: got {}", result.score);
}
