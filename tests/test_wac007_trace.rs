use chess_engine::bitboard;
use chess_engine::position::{self, Position};
use chess_engine::types::{Move, Square};
use chess_engine::uci::move_to_uci;
use chess_engine::zobrist::Zobrist;
use chess_engine::evaluate;

#[test]
fn wac007_trace() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);

    let fen = "r3k2r/ppp1pp1p/2nqb1pn/3p4/4P3/2PP1N2/PP3PPP/R1BQKB1R w KQkq - 0 1";

    // Static eval of root
    {
        let mut pos = Position::new();
        pos.set_fen(fen);
        let eval = evaluate::evaluate(&pos);
        let debug = evaluate::evaluate_debug(&pos);
        eprintln!("ROOT static eval: {}", eval);
        eprintln!("ROOT {}", debug);
    }

    // After Bxh6 (c1->h6)
    {
        let mut pos = Position::new();
        pos.set_fen(fen);
        let c1 = Square::new(2); // c1
        let h6 = Square::new(47); // h6
        let mv = Move::new(c1, h6);
        eprintln!("\nPlaying Bxh6: {}", move_to_uci(mv));
        pos.do_move(mv);
        let eval = evaluate::evaluate(&pos);
        let debug = evaluate::evaluate_debug(&pos);
        eprintln!("After Bxh6 eval (Black POV): {}", eval);
        eprintln!("After Bxh6 {}", debug);
    }

    // After Bxh6 Rxh6
    {
        let mut pos = Position::new();
        pos.set_fen(fen);
        let c1 = Square::new(2); // c1
        let h6 = Square::new(47); // h6
        let mv = Move::new(c1, h6);
        pos.do_move(mv);
        let h8 = Square::new(63); // h8
        let mv2 = Move::new(h8, h6);
        eprintln!("\nPlaying Bxh6 Rxh6: {} {}", move_to_uci(mv), move_to_uci(mv2));
        pos.do_move(mv2);
        let eval = evaluate::evaluate(&pos);
        let debug = evaluate::evaluate_debug(&pos);
        eprintln!("After Bxh6 Rxh6 eval (White POV): {}", eval);
        eprintln!("After Bxh6 Rxh6 {}", debug);
    }

    // After e5 (e4->e5)
    {
        let mut pos = Position::new();
        pos.set_fen(fen);
        let e4 = Square::new(28); // e4
        let e5 = Square::new(36); // e5
        let mv = Move::new(e4, e5);
        eprintln!("\nPlaying e5: {}", move_to_uci(mv));
        pos.do_move(mv);
        let eval = evaluate::evaluate(&pos);
        let debug = evaluate::evaluate_debug(&pos);
        eprintln!("After e5 eval (Black POV): {}", eval);
        eprintln!("After e5 {}", debug);
    }

    // After e5 Qc7 (queen retreats)
    {
        let mut pos = Position::new();
        pos.set_fen(fen);
        let e4 = Square::new(28);
        let e5 = Square::new(36);
        pos.do_move(Move::new(e4, e5));
        let d6 = Square::new(43); // d6
        let c7 = Square::new(50); // c7
        pos.do_move(Move::new(d6, c7));
        let eval = evaluate::evaluate(&pos);
        let debug = evaluate::evaluate_debug(&pos);
        eprintln!("\nAfter e5 Qc7 eval (White POV): {}", eval);
        eprintln!("After e5 Qc7 {}", debug);
    }
}
