use chess_engine::bitboard;
use chess_engine::position::{self, Position};
use chess_engine::search::{self, SearchInfo};
use chess_engine::tt::TranspositionTable;
use chess_engine::types::*;
use chess_engine::uci::move_to_uci;
use chess_engine::zobrist::Zobrist;
use chess_engine::evaluate;
use chess_engine::movegen;

/// After Qg6 fxg6, what does White see at qsearch level?
#[test]
fn after_qg6_fxg6_qsearch() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);

    let fen = "2rr3k/pp3pp1/1nnqbN1p/3pN3/2pP4/2P3Q1/PPB4P/R4RK1 w - - 0 1";
    let mut pos = Position::new();
    pos.set_fen(fen);

    // Play Qg6, then fxg6
    pos.do_move(Move::new(Square::new(22), Square::new(46))); // Qg3-g6
    pos.do_move(Move::new(Square::new(53), Square::new(46))); // f7xg6

    eprintln!("After Qg6 fxg6 (White to move):");
    let eval = evaluate::evaluate(&pos);
    eprintln!("Static eval: {}", eval);

    // White legal moves
    let mut legal = MoveList::new();
    movegen::generate_legal(&pos, &mut legal);
    eprintln!("Legal moves ({}):", legal.len());
    for i in 0..legal.len() {
        let em = &legal[i];
        eprint!("{} ", move_to_uci(em.mv));
    }
    eprintln!();

    // Check Ne5xg6+ specifically
    let nxg6 = Move::new(Square::new(36), Square::new(46)); // e5->g6
    let gives_ck = pos.gives_check(nxg6);
    eprintln!("Ne5xg6 gives check: {}", gives_ck);

    pos.do_move(nxg6);
    let mut bl = MoveList::new();
    movegen::generate_legal(&pos, &mut bl);
    eprintln!("After Ne5xg6+: {} legal moves", bl.len());
    for i in 0..bl.len() {
        let em = &bl[i];
        eprint!("{} ", move_to_uci(em.mv));
    }
    eprintln!();
    eprintln!("Is checkmate: {}", bl.len() == 0 && pos.in_check());
    pos.undo_move(nxg6);

    // Search at depth 1
    let tt = TranspositionTable::new(64);
    let mut info = SearchInfo::new();
    info.depth_limit = 1;
    let result = search::iterative_deepening(&mut pos, &mut info, &tt, 0);
    eprintln!("Depth 1: {} (score {})", move_to_uci(result.best_move), result.score);

    // Search at depth 2
    let tt2 = TranspositionTable::new(64);
    let mut info2 = SearchInfo::new();
    info2.depth_limit = 2;
    let result2 = search::iterative_deepening(&mut pos, &mut info2, &tt2, 0);
    eprintln!("Depth 2: {} (score {})", move_to_uci(result2.best_move), result2.score);

    // Search at depth 3
    let tt3 = TranspositionTable::new(64);
    let mut info3 = SearchInfo::new();
    info3.depth_limit = 3;
    let result3 = search::iterative_deepening(&mut pos, &mut info3, &tt3, 0);
    eprintln!("Depth 3: {} (score {})", move_to_uci(result3.best_move), result3.score);
}

/// Search from Black's position after Qg6, showing what fxg6 scores
#[test]
fn black_after_qg6_first_move_detail() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);

    let fen = "2rr3k/pp3pp1/1nnqbN1p/3pN3/2pP4/2P3Q1/PPB4P/R4RK1 w - - 0 1";
    let mut pos = Position::new();
    pos.set_fen(fen);

    // Play Qg6
    pos.do_move(Move::new(Square::new(22), Square::new(46)));

    eprintln!("=== Black to move after Qg6 ===");

    // What happens when Black plays fxg6?
    let fxg6 = Move::new(Square::new(53), Square::new(46)); // f7->g6
    pos.do_move(fxg6);
    // Now search from White's perspective (this is what qsearch would evaluate)
    let tt = TranspositionTable::new(64);
    let mut info = SearchInfo::new();
    info.depth_limit = 1;
    let result = search::iterative_deepening(&mut pos, &mut info, &tt, 0);
    eprintln!("After fxg6, White depth 1: {} (score {})",
        move_to_uci(result.best_move), result.score);
    pos.undo_move(fxg6);

    // What about gxf6?
    let gxf6 = Move::new(Square::new(54), Square::new(45)); // g7->f6
    pos.do_move(gxf6);
    let tt2 = TranspositionTable::new(64);
    let mut info2 = SearchInfo::new();
    info2.depth_limit = 1;
    let result2 = search::iterative_deepening(&mut pos, &mut info2, &tt2, 0);
    eprintln!("After gxf6, White depth 1: {} (score {})",
        move_to_uci(result2.best_move), result2.score);
    pos.undo_move(gxf6);
}
