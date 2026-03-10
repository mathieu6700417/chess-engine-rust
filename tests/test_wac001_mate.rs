use chess_engine::bitboard;
use chess_engine::position::{self, Position};
use chess_engine::search::{self, SearchInfo};
use chess_engine::tt::TranspositionTable;
use chess_engine::types::{Move, Square};
use chess_engine::uci::move_to_uci;
use chess_engine::zobrist::Zobrist;
use chess_engine::evaluate;

fn solve(fen: &str, depth: i32) -> (String, i32) {
    let mut pos = Position::new();
    pos.set_fen(fen);
    let tt = TranspositionTable::new(64);
    let mut info = SearchInfo::new();
    info.depth_limit = depth;
    let result = search::iterative_deepening(&mut pos, &mut info, &tt, 0);
    (move_to_uci(result.best_move), result.score)
}

#[test]
fn wac001_shallow_depths() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);

    let fen = "2rr3k/pp3pp1/1nnqbN1p/3pN3/2pP4/2P3Q1/PPB4P/R4RK1 w - - 0 1";

    // Mate in 2: Qg6 gxf6 Qh7#. Should be found at depth 3-4 latest.
    for depth in 1..=6 {
        let (best, score) = solve(fen, depth);
        eprintln!("depth {}: {} (score {})", depth, best, score);
    }
}

#[test]
fn wac001_after_qg6() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);

    // Position after Qg6
    let fen = "2rr3k/pp3pp1/1nnqbN1p/3pN3/2pP4/2P3Q1/PPB4P/R4RK1 w - - 0 1";
    let mut pos = Position::new();
    pos.set_fen(fen);

    let g3 = Square::new(22); // g3
    let g6 = Square::new(46); // g6
    pos.do_move(Move::new(g3, g6));

    eprintln!("Position after Qg6:");
    let eval = evaluate::evaluate(&pos);
    eprintln!("Static eval (Black POV): {}", eval);

    // Search from Black's side after Qg6 - should see it's being mated
    for depth in 1..=4 {
        let tt = TranspositionTable::new(64);
        let mut info = SearchInfo::new();
        info.depth_limit = depth;
        let result = search::iterative_deepening(&mut pos, &mut info, &tt, 0);
        let best = move_to_uci(result.best_move);
        eprintln!("After Qg6 depth {}: Black plays {} (score {})", depth, best, result.score);
    }
}

#[test]
fn wac001_after_qg6_gxf6() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);

    let fen = "2rr3k/pp3pp1/1nnqbN1p/3pN3/2pP4/2P3Q1/PPB4P/R4RK1 w - - 0 1";
    let mut pos = Position::new();
    pos.set_fen(fen);

    // Play Qg6
    let g3 = Square::new(22);
    let g6 = Square::new(46);
    pos.do_move(Move::new(g3, g6));

    // Play gxf6 (g7 captures Nf6)
    let g7 = Square::new(54); // g7
    let f6 = Square::new(45); // f6
    pos.do_move(Move::new(g7, f6));

    eprintln!("Position after Qg6 gxf6:");
    let eval = evaluate::evaluate(&pos);
    eprintln!("Static eval (White POV): {}", eval);

    // Search - should find Qh7# immediately
    for depth in 1..=3 {
        let tt = TranspositionTable::new(64);
        let mut info = SearchInfo::new();
        info.depth_limit = depth;
        let result = search::iterative_deepening(&mut pos, &mut info, &tt, 0);
        let best = move_to_uci(result.best_move);
        eprintln!("After Qg6 gxf6 depth {}: White plays {} (score {})", depth, best, result.score);
    }
}
