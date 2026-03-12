use chess_engine::bitboard;
use chess_engine::position::{self, Position};
use chess_engine::search::{self, SearchInfo};
use chess_engine::tt::TranspositionTable;
use chess_engine::types::*;
use chess_engine::uci::move_to_uci;
use chess_engine::zobrist::Zobrist;
use chess_engine::evaluate;
use chess_engine::movegen;

#[test]
fn trace_qg6_root_search() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);

    let fen = "2rr3k/pp3pp1/1nnqbN1p/3pN3/2pP4/2P3Q1/PPB4P/R4RK1 w - - 0 1";
    let mut pos = Position::new();
    pos.set_fen(fen);

    // Static eval at root
    let eval = evaluate::evaluate(&pos);
    eprintln!("Root static eval (White POV): {}", eval);

    // Play Qg6 manually and search from Black's perspective at various depths
    let g3 = Square::new(22);
    let g6 = Square::new(46);
    let qg6 = Move::new(g3, g6);
    pos.do_move(qg6);

    eprintln!("\n=== After Qg6 (Black to move) ===");
    let eval_after = evaluate::evaluate(&pos);
    eprintln!("Static eval (Black POV): {}", eval_after);

    // List Black's legal moves
    let mut legal = MoveList::new();
    movegen::generate_legal(&pos, &mut legal);
    eprintln!("Black legal moves ({}):", legal.len());
    for i in 0..legal.len() {
        let em = &legal[i];
        eprint!("{} ", move_to_uci(em.mv));
    }
    eprintln!();

    // Search at each depth and show Black's best response
    for depth in 1..=6 {
        let tt = TranspositionTable::new(64);
        let mut info = SearchInfo::new();
        info.depth_limit = depth;
        let result = search::iterative_deepening(&mut pos, &mut info, &tt, 0);
        eprintln!("After Qg6 depth {}: Black plays {} (score {})",
            depth, move_to_uci(result.best_move), result.score);
    }

    // Now test: after Qg6, Black plays Qxe5
    let d6 = Square::new(43);
    let e5 = Square::new(36);
    let qxe5 = Move::new(d6, e5);
    pos.do_move(qxe5);

    eprintln!("\n=== After Qg6 Qd6xe5 (White to move) ===");
    let eval_w = evaluate::evaluate(&pos);
    eprintln!("Static eval (White POV): {}", eval_w);

    // List White legal moves
    let mut wlegal = MoveList::new();
    movegen::generate_legal(&pos, &mut wlegal);
    eprintln!("White legal moves ({}):", wlegal.len());
    for i in 0..wlegal.len() {
        eprint!("{} ", move_to_uci(wlegal[i].mv));
    }
    eprintln!();

    // Check specific captures
    let h6 = Square::new(47);
    let g7 = Square::new(54);

    // Try playing Qxh6 and check if checkmate
    let qxh6 = Move::new(g6, h6);
    pos.do_move(qxh6);
    let mut black_legal = MoveList::new();
    movegen::generate_legal(&pos, &mut black_legal);
    eprintln!("After Qxh6: {} legal moves, in_check: {}, is_mate: {}",
        black_legal.len(), pos.in_check(), black_legal.len() == 0 && pos.in_check());
    pos.undo_move(qxh6);

    // Try playing Qxg7 and check if checkmate
    let qxg7 = Move::new(g6, g7);
    pos.do_move(qxg7);
    let mut black_legal = MoveList::new();
    movegen::generate_legal(&pos, &mut black_legal);
    eprintln!("After Qxg7: {} legal moves, in_check: {}, is_mate: {}",
        black_legal.len(), pos.in_check(), black_legal.len() == 0 && pos.in_check());
    pos.undo_move(qxg7);

    // Search from this position (after Qg6 Qxe5)
    for depth in 1..=3 {
        let tt = TranspositionTable::new(64);
        let mut info = SearchInfo::new();
        info.depth_limit = depth;
        let result = search::iterative_deepening(&mut pos, &mut info, &tt, 0);
        eprintln!("After Qg6 Qxe5 depth {}: White plays {} (score {})",
            depth, move_to_uci(result.best_move), result.score);
    }
}
