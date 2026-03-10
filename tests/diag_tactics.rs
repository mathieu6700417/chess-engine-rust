use chess_engine::bitboard;
use chess_engine::position::{self, Position};
use chess_engine::search::{self, SearchInfo};
use chess_engine::tt::TranspositionTable;
use chess_engine::types::{Move, Square};
use chess_engine::uci::move_to_uci;
use chess_engine::zobrist::Zobrist;

/// Diagnostic test for WAC.001: compare engine's score after Qg6 vs Ne8
/// to determine if the bug is in search (not exploring Qg6) or eval (wrong score).
#[test]
fn test_wac001_move_scores() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);

    let fen = "2rr3k/pp3pp1/1nnqbN1p/3pN3/2pP4/2P3Q1/PPB4P/R4RK1 w - - 0 1";
    let depth = 9;

    // First, run the search from the root to see what the engine picks
    {
        let mut pos = Position::new();
        pos.set_fen(fen);
        let tt = TranspositionTable::new(64);
        let mut info = SearchInfo::new();
        info.depth_limit = depth;
        let result = search::iterative_deepening(&mut pos, &mut info, &tt, 0);
        let best = move_to_uci(result.best_move);
        eprintln!("\n=== WAC.001 root search depth {} ===", depth);
        eprintln!("Engine picks: {} (score: {})", best, result.score);
    }

    // G3 = file 6, rank 2 = idx 22
    // G6 = file 6, rank 5 = idx 46
    // F6 = file 5, rank 5 = idx 45
    // E8 = file 4, rank 7 = idx 60

    let g3 = Square::new(22); // G3
    let g6 = Square::new(46); // G6
    let f6 = Square::new(45); // F6
    let e8 = Square::new(60); // E8

    // Score after Qg6 (g3->g6): search from Black's perspective
    let score_after_qg6 = {
        let mut pos = Position::new();
        pos.set_fen(fen);
        let mv = Move::new(g3, g6);
        eprintln!("\nPlaying Qg6: {}", move_to_uci(mv));
        pos.do_move(mv);
        let tt = TranspositionTable::new(64);
        let mut info = SearchInfo::new();
        info.depth_limit = depth;
        let result = search::iterative_deepening(&mut pos, &mut info, &tt, 0);
        let reply = move_to_uci(result.best_move);
        // Score is from Black's perspective, negate for White's perspective
        eprintln!("After Qg6: Black's best reply = {}, score (Black POV) = {}, score (White POV) = {}",
            reply, result.score, -result.score);
        -result.score
    };

    // Score after Ne8 (f6->e8): search from Black's perspective
    let score_after_ne8 = {
        let mut pos = Position::new();
        pos.set_fen(fen);
        let mv = Move::new(f6, e8);
        eprintln!("\nPlaying Ne8: {}", move_to_uci(mv));
        pos.do_move(mv);
        let tt = TranspositionTable::new(64);
        let mut info = SearchInfo::new();
        info.depth_limit = depth;
        let result = search::iterative_deepening(&mut pos, &mut info, &tt, 0);
        let reply = move_to_uci(result.best_move);
        eprintln!("After Ne8: Black's best reply = {}, score (Black POV) = {}, score (White POV) = {}",
            reply, result.score, -result.score);
        -result.score
    };

    eprintln!("\n=== WAC.001 SUMMARY ===");
    eprintln!("Score after Qg6 (White POV): {}", score_after_qg6);
    eprintln!("Score after Ne8 (White POV): {}", score_after_ne8);
    if score_after_qg6 > score_after_ne8 {
        eprintln!("CONCLUSION: Qg6 scores higher => search issue (not exploring Qg6 at root)");
    } else {
        eprintln!("CONCLUSION: Ne8 scores higher => eval issue (engine misjudges position after Qg6)");
    }
}
