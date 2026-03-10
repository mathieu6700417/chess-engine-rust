use chess_engine::bitboard;
use chess_engine::position::{self, Position};
use chess_engine::search::{self, SearchInfo};
use chess_engine::tt::TranspositionTable;
use chess_engine::uci::move_to_uci;
use chess_engine::zobrist::Zobrist;
use chess_engine::evaluate;

fn solve(fen: &str, depth: i32) -> (String, i32) {
    let mut pos = Position::new();
    pos.set_fen(fen);
    let tt = TranspositionTable::new(16);
    let mut info = SearchInfo::new();
    info.depth_limit = depth;
    let result = search::iterative_deepening(&mut pos, &mut info, &tt, 0);
    (move_to_uci(result.best_move), result.score)
}

#[test]
fn eval_starting_pos() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);

    // Starting position - should be near 0
    let mut pos = Position::new();
    pos.set_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
    let eval = evaluate::evaluate(&pos);
    let debug = evaluate::evaluate_debug(&pos);
    eprintln!("Starting pos eval: {}", eval);
    eprintln!("{}", debug);
}

#[test]
fn wac007_analysis() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);

    // WAC.007: e5 attacks queen on d6 and traps Nh6
    let fen = "r3k2r/ppp1pp1p/2nqb1pn/3p4/4P3/2PP1N2/PP3PPP/R1BQKB1R w KQkq - 0 1";
    let mut pos = Position::new();
    pos.set_fen(fen);

    let eval = evaluate::evaluate(&pos);
    let debug = evaluate::evaluate_debug(&pos);
    eprintln!("WAC.007 static eval: {}", eval);
    eprintln!("{}", debug);

    // Try both candidate moves at increasing depth
    for depth in &[6, 8, 10, 12] {
        let (best, score) = solve(fen, *depth);
        eprintln!("depth {}: {} (score {})", depth, best, score);
    }
}

#[test]
fn wac033_fixed() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);

    // Fixed FEN with Black queen on d8
    let fen = "r1bqk1nr/pppp1ppp/2n1p3/8/1bBP4/2N2N2/PPP2PPP/R1BQK2R w KQkq - 0 1";
    let (best, score) = solve(fen, 10);
    eprintln!("WAC.033 (fixed): {} (score {})", best, score);
}
