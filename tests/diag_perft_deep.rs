use chess_engine::bitboard;
use chess_engine::movegen;
use chess_engine::position::{self, Position};
use chess_engine::types::*;
use chess_engine::zobrist::Zobrist;

fn perft(pos: &mut Position, depth: i32) -> u64 {
    if depth == 0 {
        return 1;
    }
    let mut moves = MoveList::new();
    movegen::generate_legal(pos, &mut moves);
    if depth == 1 {
        return moves.len() as u64;
    }
    let mut nodes: u64 = 0;
    for i in 0..moves.len() {
        pos.do_move(moves[i].mv);
        nodes += perft(pos, depth - 1);
        pos.undo_move(moves[i].mv);
    }
    nodes
}

fn run_perft(fen: &str, depth: i32, expected: u64) {
    let mut pos = Position::new();
    pos.set_fen(fen);
    let result = perft(&mut pos, depth);
    assert_eq!(result, expected,
        "Perft({}) for '{}': got {} expected {}", depth, fen, result, expected);
}

#[test]
fn test_perft_startpos_depth5() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);
    run_perft("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", 5, 4865609);
}

#[test]
fn test_perft_kiwipete_depth4() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);
    run_perft("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1", 4, 4085603);
}

#[test]
fn test_perft_pos3_depth5() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);
    run_perft("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", 5, 674624);
}

#[test]
fn test_perft_pos4_depth5() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);
    run_perft("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1", 5, 15833292);
}

#[test]
fn test_perft_pos5_depth4() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);
    run_perft("rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8", 4, 2103487);
}

#[test]
fn test_perft_pos6_depth4() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);
    run_perft("r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10", 4, 3894594);
}
