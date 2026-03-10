use chess_engine::bitboard;
use chess_engine::position::{self, Position};
use chess_engine::movegen;
use chess_engine::uci::move_to_uci;
use chess_engine::zobrist::Zobrist;

#[test]
fn test_qg6_is_generated() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);

    let mut pos = Position::new();
    pos.set_fen("2rr3k/pp3pp1/1nnqbN1p/3pN3/2pP4/2P3Q1/PPB4P/R4RK1 w - - 0 1");

    let mut legal_moves = Vec::new();
    movegen::generate_legal(&pos, &mut legal_moves);

    let mut found_qg6 = false;
    eprintln!("All legal moves ({}):", legal_moves.len());
    for ext in &legal_moves {
        let uci = move_to_uci(ext.mv);
        if uci == "g3g6" {
            found_qg6 = true;
        }
    }

    eprintln!("Queen moves from g3:");
    for ext in &legal_moves {
        let uci = move_to_uci(ext.mv);
        if uci.starts_with("g3") {
            eprintln!("  {}", uci);
        }
    }

    assert!(found_qg6, "Qg6 (g3g6) should be a legal move!");
}
