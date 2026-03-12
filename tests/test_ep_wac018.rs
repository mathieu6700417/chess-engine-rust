use chess_engine::bitboard;
use chess_engine::position::{self, Position};
use chess_engine::movegen;
use chess_engine::types::*;
use chess_engine::uci::move_to_uci;
use chess_engine::zobrist::Zobrist;
use chess_engine::evaluate;

#[test]
fn ep_generation() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);

    // WAC.026: en passant position - dxc6 e.p.
    let fen = "rnbqkb1r/pp3ppp/3p4/2pPn3/4P3/8/PP2BPPP/RNBQK2R w KQkq c6 0 1";
    let mut pos = Position::new();
    pos.set_fen(fen);

    // Generate all legal moves
    let mut list = MoveList::new();
    movegen::generate_legal(&pos, &mut list);

    let mut found_ep = false;
    for i in 0..list.len() {
        let uci = move_to_uci(list[i].mv);
        if uci == "d5c6" {
            eprintln!("Found EP move: {} (type: {:?})", uci, list[i].mv.move_type());
            found_ep = true;
        }
    }
    if !found_ep {
        eprintln!("EP move d5c6 NOT found in legal moves!");
        eprintln!("All legal moves ({}):", list.len());
        for i in 0..list.len() {
            eprint!("{} ", move_to_uci(list[i].mv));
        }
        eprintln!();
    }

    // Also check static eval
    let eval = evaluate::evaluate(&pos);
    let debug = evaluate::evaluate_debug(&pos);
    eprintln!("\nStatic eval: {}", eval);
    eprintln!("{}", debug);
}
