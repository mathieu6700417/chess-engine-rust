use chess_engine::bitboard;
use chess_engine::position::{self, Position};
use chess_engine::search::{self, SearchInfo};
use chess_engine::tt::TranspositionTable;
use chess_engine::movegen;
use chess_engine::types::*;
use chess_engine::uci::move_to_uci;
use chess_engine::zobrist::Zobrist;
use chess_engine::evaluate;

#[test]
fn after_qg6_fxg6_find_mate() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);

    // Start from root position
    let fen = "2rr3k/pp3pp1/1nnqbN1p/3pN3/2pP4/2P3Q1/PPB4P/R4RK1 w - - 0 1";
    let mut pos = Position::new();
    pos.set_fen(fen);

    // Play Qg6 (g3->g6)
    let g3 = Square::new(22);
    let g6 = Square::new(46);
    pos.do_move(Move::new(g3, g6));

    // Play f7xg6 (f7->g6, captures queen)
    let f7 = Square::new(53);
    pos.do_move(Move::new(f7, g6));

    // Now White to move. Should find Ne5xg6# (e5->g6, checkmate)
    eprintln!("After Qg6 fxg6 (White to move):");

    // Check what piece is on each square
    let e5 = Square::new(36); // e5
    eprintln!("Piece on e5: {:?}", pos.piece_on(e5));
    eprintln!("Piece on f6: {:?}", pos.piece_on(Square::new(45)));
    eprintln!("Piece on g6: {:?}", pos.piece_on(g6));
    eprintln!("Piece on h8: {:?}", pos.piece_on(Square::new(63)));

    // Generate legal moves and check for Nxg6
    let mut list = MoveList::new();
    movegen::generate_legal(&pos, &mut list);
    eprintln!("Legal moves ({}):", list.len());
    for i in 0..list.len() {
        eprint!("{} ", move_to_uci(list[i].mv));
    }
    eprintln!();

    // Check if e5g6 is in the list
    let has_nxg6 = list.as_slice().iter().any(|em| move_to_uci(em.mv) == "e5g6");
    eprintln!("Has Ne5xg6: {}", has_nxg6);

    // Static eval
    let eval = evaluate::evaluate(&pos);
    eprintln!("Static eval (White POV): {}", eval);

    // Search
    let tt = TranspositionTable::new(64);
    let mut info = SearchInfo::new();
    info.depth_limit = 3;
    let result = search::iterative_deepening(&mut pos, &mut info, &tt, 0);
    eprintln!("Search result: {} (score {})", move_to_uci(result.best_move), result.score);
}

#[test]
fn after_qg6_nxg6_is_checkmate() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);

    let fen = "2rr3k/pp3pp1/1nnqbN1p/3pN3/2pP4/2P3Q1/PPB4P/R4RK1 w - - 0 1";
    let mut pos = Position::new();
    pos.set_fen(fen);

    // Qg6
    pos.do_move(Move::new(Square::new(22), Square::new(46)));
    // fxg6
    pos.do_move(Move::new(Square::new(53), Square::new(46)));
    // Ne5xg6
    let e5 = Square::new(36);
    let g6 = Square::new(46);
    let mv = Move::new(e5, g6);
    eprintln!("Playing Nxg6: {}", move_to_uci(mv));
    pos.do_move(mv);

    // Check if Black is in checkmate
    let mut black_moves = MoveList::new();
    movegen::generate_legal(&pos, &mut black_moves);
    eprintln!("Black legal moves after Nxg6: {}", black_moves.len());
    for i in 0..black_moves.len() {
        eprint!("{} ", move_to_uci(black_moves[i].mv));
    }
    eprintln!();
    eprintln!("Is checkmate: {}", black_moves.len() == 0 && pos.in_check());
}
