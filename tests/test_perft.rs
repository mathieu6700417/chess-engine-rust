use chess_engine::bitboard;
use chess_engine::movegen;
use chess_engine::position::Position;
use chess_engine::types::*;
use chess_engine::uci::move_to_uci;

fn perft(pos: &mut Position, depth: i32) -> u64 {
    if depth == 0 {
        return 1;
    }

    let mut moves = Vec::new();
    movegen::generate_legal_safe(pos, &mut moves);

    let mut nodes = 0u64;
    for em in &moves {
        pos.do_move(em.mv);
        nodes += perft(pos, depth - 1);
        pos.undo_move(em.mv);
    }

    nodes
}

fn sq_str(sq: Square) -> String {
    format!("{}{}", (b'a' + sq.file()) as char, (b'1' + sq.rank()) as char)
}

#[test]
fn test_perft_depth3() {
    bitboard::init();
    let mut pos = Position::new();
    pos.set_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");

    assert_eq!(perft(&mut pos, 1), 20);
    assert_eq!(perft(&mut pos, 2), 400);
    assert_eq!(perft(&mut pos, 3), 8902);
}

#[test]
fn test_perft_depth4() {
    bitboard::init();
    let mut pos = Position::new();
    pos.set_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
    assert_eq!(perft(&mut pos, 4), 197281);
}

#[test]
fn test_perft_depth4_divide() {
    bitboard::init();
    let mut pos = Position::new();
    pos.set_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");

    let mut moves = Vec::new();
    movegen::generate_legal(&pos, &mut moves);

    let mut total = 0u64;
    for em in &moves {
        pos.do_move(em.mv);
        let n = perft(&mut pos, 3);
        pos.undo_move(em.mv);
        println!("{}: {}", move_to_uci(em.mv), n);
        total += n;
    }
    println!("total: {}", total);
    // Known correct values for perft(4) divide from startpos:
    // Total should be 197281
}

#[test]
fn test_castling_perft() {
    bitboard::init();
    // Position where white can castle kingside
    let mut pos = Position::new();
    pos.set_fen("r1bqkbnr/pppppppp/2n5/8/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3");
    let mut moves = Vec::new();
    movegen::generate_legal_safe(&mut pos, &mut moves);
    let uci_moves: Vec<String> = moves.iter().map(|em| move_to_uci(em.mv)).collect();
    println!("Moves from position: {:?}", uci_moves);
    // After 1.e4 Nc6 2.Nf3, white should not be able to castle yet (bishop blocks)
    assert!(!uci_moves.contains(&"e1g1".to_string()), "Should not be able to castle with bishop blocking");

    // Position where white CAN castle
    let mut pos2 = Position::new();
    pos2.set_fen("r1bqkbnr/pppppppp/2n5/8/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 4 4");
    let mut moves2 = Vec::new();
    movegen::generate_legal_safe(&mut pos2, &mut moves2);
    let uci_moves2: Vec<String> = moves2.iter().map(|em| move_to_uci(em.mv)).collect();
    println!("Moves from position 2: {:?}", uci_moves2);
    assert!(uci_moves2.contains(&"e1g1".to_string()), "Should be able to castle kingside");
}

#[test]
fn test_perft_after_e4_divide() {
    bitboard::init();
    let mut pos = Position::new();
    pos.set_fen("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1");
    
    let mut moves = Vec::new();
    movegen::generate_legal_safe(&mut pos, &mut moves);
    
    let mut total = 0u64;
    for em in &moves {
        pos.do_move(em.mv);
        let n = perft(&mut pos, 2);
        pos.undo_move(em.mv);
        println!("{}: {}", move_to_uci(em.mv), n);
        total += n;
    }
    println!("total: {}", total);
}

#[test]
fn test_after_e4_e5_moves() {
    bitboard::init();
    let mut pos = Position::new();
    pos.set_fen("rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq e6 0 2");
    
    let mut moves = Vec::new();
    movegen::generate_legal_safe(&mut pos, &mut moves);
    let uci_moves: Vec<String> = moves.iter().map(|em| move_to_uci(em.mv)).collect();
    println!("After 1.e4 e5, white has {} moves: {:?}", moves.len(), uci_moves);
    assert_eq!(moves.len(), 29, "Should have 29 legal moves");
}

#[test]
fn test_perft_after_e4_e5_nf3() {
    bitboard::init();
    let mut pos = Position::new();
    pos.set_fen("rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2");
    
    let mut moves = Vec::new();
    movegen::generate_legal_safe(&mut pos, &mut moves);
    let uci_moves: Vec<String> = moves.iter().map(|em| move_to_uci(em.mv)).collect();
    println!("After 1.e4 e5 2.Nf3, black has {} moves: {:?}", moves.len(), uci_moves);
    // Correct: 29 legal moves
}

#[test]
fn test_bishop_f8_attacks() {
    bitboard::init();
    // After 1.e4 e5 2.Nf3, board:
    // rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R
    let pos = Position::new();
    // Occupied squares
    let mut pos2 = Position::new();
    pos2.set_fen("rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2");
    let occupied = pos2.occupied();
    
    // Bishop on f8 = square 61 (file 5, rank 7)
    let f8 = Square::new(61);
    let attacks = bitboard::bishop_attacks(f8, occupied);
    
    println!("Bishop attacks from f8:");
    for r in (0..8).rev() {
        for f in 0..8 {
            let sq = Square::new(r * 8 + f);
            if attacks & bitboard::square_bb(sq) != 0 {
                print!("X ");
            } else {
                print!(". ");
            }
        }
        println!();
    }
    
    // Should include: e7, d6, c5, b4, a3 (diagonal), g7 (blocked by pawn)
    assert!(attacks & bitboard::square_bb(Square::E7) != 0, "Should attack e7");
    assert!(attacks & bitboard::square_bb(Square::D6) != 0, "Should attack d6");
    assert!(attacks & bitboard::square_bb(Square::C5) != 0, "Should attack c5");
    assert!(attacks & bitboard::square_bb(Square::B4) != 0, "Should attack b4");
    assert!(attacks & bitboard::square_bb(Square::A3) != 0, "Should attack a3");
}

#[test]
fn test_bishop_f8_compare() {
    bitboard::init();
    let mut pos = Position::new();
    pos.set_fen("rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2");
    let occupied = pos.occupied();
    let f8 = Square::new(61);
    
    let magic_result = bitboard::bishop_attacks(f8, occupied);
    let fallback = bitboard::sliding_attacks(f8, occupied, &[(1i8, 1), (1, -1), (-1, 1), (-1, -1)]);
    
    println!("Magic:    {:#018x}", magic_result);
    println!("Fallback: {:#018x}", fallback);
    
    if magic_result != fallback {
        println!("MISMATCH! Magic is wrong.");
        println!("Occupied: {:#018x}", occupied);
        println!("Bishop mask for f8:");
        let mask = {
            let f = 5i8;
            let r = 7i8;
            let mut mask = 0u64;
            for (df, dr) in &[(1i8, 1i8), (1, -1), (-1, 1), (-1, -1)] {
                let mut cf = f + df;
                let mut cr = r + dr;
                while cf > 0 && cf < 7 && cr > 0 && cr < 7 {
                    mask |= 1u64 << (cr * 8 + cf);
                    cf += df;
                    cr += dr;
                }
            }
            mask
        };
        println!("Mask: {:#018x}", mask);
        println!("Masked occupancy: {:#018x}", occupied & mask);
    }
    
    assert_eq!(magic_result, fallback, "Magic attacks should match fallback");
}
