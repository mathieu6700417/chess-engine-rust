use chess_engine::bitboard;
use chess_engine::position::{self, Position};
use chess_engine::evaluate;
use chess_engine::zobrist::Zobrist;

fn flip_fen(fen: &str) -> String {
    let parts: Vec<&str> = fen.split_whitespace().collect();
    let board = parts[0];

    let ranks: Vec<&str> = board.split('/').collect();
    let flipped_ranks: Vec<String> = ranks.iter().rev().map(|rank| {
        rank.chars().map(|c| {
            if c.is_uppercase() { c.to_lowercase().next().unwrap() }
            else if c.is_lowercase() { c.to_uppercase().next().unwrap() }
            else { c }
        }).collect::<String>()
    }).collect();
    let flipped_board = flipped_ranks.join("/");

    let stm = if parts[1] == "w" { "b" } else { "w" };

    let castling = if parts[2] == "-" {
        "-".to_string()
    } else {
        parts[2].chars().map(|c| {
            if c.is_uppercase() { c.to_lowercase().next().unwrap() }
            else { c.to_uppercase().next().unwrap() }
        }).collect::<String>()
    };

    let ep = if parts[3] == "-" {
        "-".to_string()
    } else {
        let file = parts[3].chars().nth(0).unwrap();
        let rank = parts[3].chars().nth(1).unwrap();
        let flipped_rank = (b'1' + (b'8' - rank as u8)) as char;
        format!("{}{}", file, flipped_rank)
    };

    format!("{} {} {} {} {} {}", flipped_board, stm, castling, ep,
            parts.get(4).unwrap_or(&"0"), parts.get(5).unwrap_or(&"1"))
}

#[test]
fn test_eval_mirror_symmetry() {
    bitboard::init();
    let zobrist = Zobrist::new();
    position::init_position(&zobrist);

    let positions = vec![
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
        "r1bqkbnr/pppppppp/2n5/8/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 2 2",
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
        "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
        "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
    ];

    let mut failures = 0;
    for fen in &positions {
        let mut pos = Position::new();
        pos.set_fen(fen);
        let eval_orig = evaluate::evaluate(&pos);

        let flipped = flip_fen(fen);
        pos.set_fen(&flipped);
        let eval_flip = evaluate::evaluate(&pos);

        let diff = (eval_orig - eval_flip).abs();
        if diff != 0 {
            failures += 1;
            eprintln!("MIRROR FAIL diff={:+} | orig={:+} flip={:+} | {}",
                      diff, eval_orig, eval_flip, fen);
        }
    }
    assert_eq!(failures, 0, "{} positions failed mirror symmetry", failures);
}
