use chess_engine::bitboard;
use chess_engine::position::{self, Position};
use chess_engine::search::{self, SearchInfo};
use chess_engine::tt::TranspositionTable;
use chess_engine::uci::move_to_uci;
use chess_engine::zobrist::Zobrist;

#[test]
fn wac001_depths() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);

    let fen = "2rr3k/pp3pp1/1nnqbN1p/3pN3/2pP4/2P3Q1/PPB4P/R4RK1 w - - 0 1";

    for depth in 1..=10 {
        let mut pos = Position::new();
        pos.set_fen(fen);
        let tt = TranspositionTable::new(64);
        let mut info = SearchInfo::new();
        info.depth_limit = depth;
        let result = search::iterative_deepening(&mut pos, &mut info, &tt, 0);
        let best = move_to_uci(result.best_move);
        eprintln!("depth {:2}: {} (score {})", depth, best, result.score);
        if best == "g3g6" {
            eprintln!(">>> Found Qg6 at depth {}!", depth);
            break;
        }
    }
}
