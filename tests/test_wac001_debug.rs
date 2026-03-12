use chess_engine::bitboard;
use chess_engine::position::{self, Position};
use chess_engine::search::{self, SearchInfo};
use chess_engine::tt::TranspositionTable;
use chess_engine::movegen;
use chess_engine::types::*;
use chess_engine::uci::move_to_uci;
use chess_engine::zobrist::Zobrist;

#[test]
fn after_qg6_black_to_move() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);

    let fen = "2rr3k/pp3pp1/1nnqbN1p/3pN3/2pP4/2P3Q1/PPB4P/R4RK1 w - - 0 1";
    let mut pos = Position::new();
    pos.set_fen(fen);

    // Play Qg6
    pos.do_move(Move::new(Square::new(22), Square::new(46)));

    eprintln!("After Qg6 - Black to move");
    eprintln!("Position after Qg6:");

    // Print all Black's legal moves
    let mut list = MoveList::new();
    movegen::generate_legal(&pos, &mut list);
    eprintln!("Black legal moves ({}):", list.len());
    for i in 0..list.len() {
        let em = &list[i];
        eprint!("{} ", move_to_uci(em.mv));
    }
    eprintln!();

    // Search at depths 1, 2, 3
    for depth in 1..=4 {
        let tt = TranspositionTable::new(64);
        let mut info = SearchInfo::new();
        info.depth_limit = depth;
        let result = search::iterative_deepening(&mut pos, &mut info, &tt, 0);
        eprintln!("depth {}: {} (score {})", depth, move_to_uci(result.best_move), result.score);
    }
}

#[test]
fn after_qg6_gxf6_white_qsearch() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);

    let fen = "2rr3k/pp3pp1/1nnqbN1p/3pN3/2pP4/2P3Q1/PPB4P/R4RK1 w - - 0 1";
    let mut pos = Position::new();
    pos.set_fen(fen);

    // Play Qg6 gxf6
    pos.do_move(Move::new(Square::new(22), Square::new(46)));
    pos.do_move(Move::new(Square::new(54), Square::new(45))); // g7xf6

    eprintln!("After Qg6 gxf6 - White to move");

    // Search at depth 1 should find Qh7#
    for depth in 1..=2 {
        let tt = TranspositionTable::new(64);
        let mut info = SearchInfo::new();
        info.depth_limit = depth;
        let result = search::iterative_deepening(&mut pos, &mut info, &tt, 0);
        eprintln!("depth {}: {} (score {})", depth, move_to_uci(result.best_move), result.score);
    }
}

#[test]
fn after_qg6_nxe5_white_response() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);

    let fen = "2rr3k/pp3pp1/1nnqbN1p/3pN3/2pP4/2P3Q1/PPB4P/R4RK1 w - - 0 1";
    let mut pos = Position::new();
    pos.set_fen(fen);

    // Play Qg6 Nc6xe5
    pos.do_move(Move::new(Square::new(22), Square::new(46)));
    pos.do_move(Move::new(Square::new(42), Square::new(36))); // c6->e5 (Nc6xe5)

    eprintln!("After Qg6 Nxe5 - White to move");

    // White should have devastating threats (Qg7#, Qh7# etc)
    for depth in 1..=3 {
        let tt = TranspositionTable::new(64);
        let mut info = SearchInfo::new();
        info.depth_limit = depth;
        let result = search::iterative_deepening(&mut pos, &mut info, &tt, 0);
        eprintln!("depth {}: {} (score {})", depth, move_to_uci(result.best_move), result.score);
    }
}
