use chess_engine::bitboard;
use chess_engine::position::{self, Position};
use chess_engine::evaluate;
use chess_engine::zobrist::Zobrist;

#[test]
fn check_eval_values() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);

    let positions = vec![
        ("startpos", "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"),
        ("WAC1", "2rr3k/pp3pp1/1nnqbN1p/3pN3/2pP4/2P3Q1/PPB4P/R4RK1 w - - 0 1"),
        ("WAC3", "5rk1/1ppb3p/p1pb4/6q1/3P1p1r/2P1R2P/PP1BQ1P1/5RK1 b - - 0 1"),
        ("WAC15", "r1bqk2r/ppp1nppp/4p3/n5N1/2BPp3/P1P5/2P2PPP/R1BQK2R w KQkq - 0 1"),
        ("WAC17", "2r3k1/pbr1q2p/1p2pnp1/3p4/3P4/1P1BRP2/PB1Q2PP/5RK1 w - - 0 1"),
        ("equal", "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10"),
    ];

    for (name, fen) in &positions {
        let mut pos = Position::new();
        pos.set_fen(fen);
        let eval = evaluate::evaluate(&pos);
        let debug = evaluate::evaluate_debug(&pos);
        eprintln!("{}: eval = {} cp | {}", name, eval, debug);
    }
}
