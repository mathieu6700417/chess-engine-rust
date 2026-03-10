use chess_engine::bitboard;
use chess_engine::position::{self, Position};
use chess_engine::search::{self, SearchInfo};
use chess_engine::tt::TranspositionTable;
use chess_engine::uci::move_to_uci;
use chess_engine::zobrist::Zobrist;

fn solve(fen: &str, depth: i32) -> (String, i32) {
    let mut pos = Position::new();
    pos.set_fen(fen);
    let tt = TranspositionTable::new(16);
    let mut info = SearchInfo::new();
    info.depth_limit = depth;
    let result = search::iterative_deepening(&mut pos, &mut info, &tt, 0);
    (move_to_uci(result.best_move), result.score)
}

#[test]
fn wac_individual() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);

    // WAC.008: dead simple pawn promotion
    let (best, score) = solve("8/PPPk4/8/8/8/8/4Kppp/8 w - - 0 1", 8);
    eprintln!("WAC.008 a8=Q: {} (score {})", best, score);

    // WAC.010: Qd1+ (simple queen check winning)
    let (best, score) = solve("1k1r4/pp1b1R2/3q2pp/4p3/2B5/4Q3/PPP2B2/2K5 b - - 0 1", 8);
    eprintln!("WAC.010 Qd1+: {} (score {})", best, score);

    // WAC.007: e5 (simple pawn push gaining space/tempo)
    let (best, score) = solve("r3k2r/ppp1pp1p/2nqb1pn/3p4/4P3/2PP1N2/PP3PPP/R1BQKB1R w KQkq - 0 1", 8);
    eprintln!("WAC.007 e5: {} (score {})", best, score);

    // WAC.021 Bxf7+ (simple sacrifice winning material)
    let (best, score) = solve("r1bqk2r/ppp1nppp/4p3/n5N1/2BPp3/P1P5/2P2PPP/R1BQK2R w KQkq - 0 1", 8);
    eprintln!("WAC.021 Bxf7+: {} (score {})", best, score);

    // WAC.033: Qa4 (simple pin/fork of Nc6 and Bb4)
    let (best, score) = solve("r1b1k1nr/pppp1ppp/2n1p3/8/1bBP4/2N2N2/PPP2PPP/R1BQK2R w KQkq - 0 1", 10);
    eprintln!("WAC.033 Qa4: {} (score {})", best, score);
}
