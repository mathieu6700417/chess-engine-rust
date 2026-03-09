use chess_engine::bitboard::*;
use chess_engine::types::*;

fn setup() {
    use std::sync::Once;
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        init();
    });
}

// ============================================================================
// Bitboard constants
// ============================================================================

#[test]
fn test_file_a_bb() {
    assert_eq!(FILE_A_BB, 0x0101010101010101);
    assert_eq!(popcount(FILE_A_BB), 8);
}

#[test]
fn test_file_h_bb() {
    assert_eq!(FILE_H_BB, 0x8080808080808080);
    assert_eq!(popcount(FILE_H_BB), 8);
}

#[test]
fn test_rank_1_bb() {
    assert_eq!(RANK_1_BB, 0xFF);
    assert_eq!(popcount(RANK_1_BB), 8);
}

#[test]
fn test_rank_8_bb() {
    assert_eq!(RANK_8_BB, 0xFF00000000000000);
    assert_eq!(popcount(RANK_8_BB), 8);
}

#[test]
fn test_queen_side_bb() {
    assert_eq!(QUEEN_SIDE, FILE_A_BB | FILE_B_BB | FILE_C_BB | FILE_D_BB);
    assert_eq!(popcount(QUEEN_SIDE), 32);
}

#[test]
fn test_king_side_bb() {
    assert_eq!(KING_SIDE, FILE_E_BB | FILE_F_BB | FILE_G_BB | FILE_H_BB);
    assert_eq!(popcount(KING_SIDE), 32);
}

#[test]
fn test_center_files_bb() {
    assert_eq!(CENTER_FILES, FILE_C_BB | FILE_D_BB | FILE_E_BB | FILE_F_BB);
}

// ============================================================================
// Bit operations
// ============================================================================

#[test]
fn test_popcount() {
    assert_eq!(popcount(0), 0);
    assert_eq!(popcount(1), 1);
    assert_eq!(popcount(0xFF), 8);
    assert_eq!(popcount(u64::MAX), 64);
}

#[test]
fn test_lsb() {
    assert_eq!(lsb(1), 0);
    assert_eq!(lsb(0x80), 7);
    assert_eq!(lsb(0x100), 8);
}

#[test]
fn test_pop_lsb() {
    let mut bb = 0b1010u64;
    let sq = pop_lsb(&mut bb);
    assert_eq!(sq, Square::new(1));
    assert_eq!(bb, 0b1000);
    let sq2 = pop_lsb(&mut bb);
    assert_eq!(sq2, Square::new(3));
    assert_eq!(bb, 0);
}

#[test]
fn test_more_than_one() {
    assert!(!more_than_one(0));
    assert!(!more_than_one(1));
    assert!(!more_than_one(0x8000000000000000));
    assert!(more_than_one(3));
    assert!(more_than_one(0xFF));
}

// ============================================================================
// Square-based bitboard operations
// ============================================================================

#[test]
fn test_square_bb() {
    assert_eq!(square_bb(Square::A1), 1);
    assert_eq!(square_bb(Square::H8), 1u64 << 63);
    assert_eq!(square_bb(Square::E4), 1u64 << 28);
}

#[test]
fn test_file_bb() {
    assert_eq!(file_bb(Square::A1), FILE_A_BB);
    assert_eq!(file_bb(Square::A8), FILE_A_BB);
    assert_eq!(file_bb(Square::H1), FILE_H_BB);
}

#[test]
fn test_rank_bb() {
    assert_eq!(rank_bb(Square::A1), RANK_1_BB);
    assert_eq!(rank_bb(Square::H1), RANK_1_BB);
    assert_eq!(rank_bb(Square::A8), RANK_8_BB);
}

// ============================================================================
// Directional shifts
// ============================================================================

#[test]
fn test_shift_north() {
    let e4 = square_bb(Square::E4);
    let e5 = square_bb(Square::E5);
    assert_eq!(shift_north(e4), e5);
}

#[test]
fn test_shift_north_rank8_disappears() {
    let a8 = square_bb(Square::A8);
    assert_eq!(shift_north(a8), 0);
}

#[test]
fn test_shift_south() {
    let e4 = square_bb(Square::E4);
    let e3 = square_bb(Square::E3);
    assert_eq!(shift_south(e4), e3);
}

#[test]
fn test_shift_south_rank1_disappears() {
    let a1 = square_bb(Square::A1);
    assert_eq!(shift_south(a1), 0);
}

#[test]
fn test_shift_east_no_wrap() {
    let e4 = square_bb(Square::E4);
    let f4 = square_bb(Square::F4);
    assert_eq!(shift_east(e4), f4);
}

#[test]
fn test_shift_east_h_file_disappears() {
    let h4 = square_bb(Square::H4);
    assert_eq!(shift_east(h4), 0);
}

#[test]
fn test_shift_west_no_wrap() {
    let e4 = square_bb(Square::E4);
    let d4 = square_bb(Square::D4);
    assert_eq!(shift_west(e4), d4);
}

#[test]
fn test_shift_west_a_file_disappears() {
    let a4 = square_bb(Square::A4);
    assert_eq!(shift_west(a4), 0);
}

#[test]
fn test_shift_north_east() {
    let e4 = square_bb(Square::E4);
    let f5 = square_bb(Square::F5);
    assert_eq!(shift_north_east(e4), f5);
}

#[test]
fn test_shift_north_east_h_file_disappears() {
    let h4 = square_bb(Square::H4);
    assert_eq!(shift_north_east(h4), 0);
}

#[test]
fn test_shift_north_west() {
    let e4 = square_bb(Square::E4);
    let d5 = square_bb(Square::D5);
    assert_eq!(shift_north_west(e4), d5);
}

#[test]
fn test_shift_south_east() {
    let e4 = square_bb(Square::E4);
    let f3 = square_bb(Square::F3);
    assert_eq!(shift_south_east(e4), f3);
}

#[test]
fn test_shift_south_west() {
    let e4 = square_bb(Square::E4);
    let d3 = square_bb(Square::D3);
    assert_eq!(shift_south_west(e4), d3);
}

// ============================================================================
// Pawn attacks
// ============================================================================

#[test]
fn test_pawn_attacks_white_center() {
    setup();
    let attacks = pawn_attacks(Color::White, Square::E4);
    assert!(attacks & square_bb(Square::D5) != 0);
    assert!(attacks & square_bb(Square::F5) != 0);
    assert_eq!(popcount(attacks), 2);
}

#[test]
fn test_pawn_attacks_white_a_file() {
    setup();
    let attacks = pawn_attacks(Color::White, Square::A2);
    assert!(attacks & square_bb(Square::B3) != 0);
    assert_eq!(popcount(attacks), 1); // Only one attack from a-file
}

#[test]
fn test_pawn_attacks_white_h_file() {
    setup();
    let attacks = pawn_attacks(Color::White, Square::H2);
    assert!(attacks & square_bb(Square::G3) != 0);
    assert_eq!(popcount(attacks), 1);
}

#[test]
fn test_pawn_attacks_black_center() {
    setup();
    let attacks = pawn_attacks(Color::Black, Square::E5);
    assert!(attacks & square_bb(Square::D4) != 0);
    assert!(attacks & square_bb(Square::F4) != 0);
    assert_eq!(popcount(attacks), 2);
}

// ============================================================================
// Knight attacks
// ============================================================================

#[test]
fn test_knight_attacks_center() {
    setup();
    let attacks = knight_attacks(Square::E4);
    assert_eq!(popcount(attacks), 8);
    assert!(attacks & square_bb(Square::D6) != 0);
    assert!(attacks & square_bb(Square::F6) != 0);
    assert!(attacks & square_bb(Square::G5) != 0);
    assert!(attacks & square_bb(Square::G3) != 0);
    assert!(attacks & square_bb(Square::F2) != 0);
    assert!(attacks & square_bb(Square::D2) != 0);
    assert!(attacks & square_bb(Square::C3) != 0);
    assert!(attacks & square_bb(Square::C5) != 0);
}

#[test]
fn test_knight_attacks_corner() {
    setup();
    let attacks = knight_attacks(Square::A1);
    assert_eq!(popcount(attacks), 2);
    assert!(attacks & square_bb(Square::B3) != 0);
    assert!(attacks & square_bb(Square::C2) != 0);
}

#[test]
fn test_knight_attacks_edge() {
    setup();
    let attacks = knight_attacks(Square::A4);
    assert_eq!(popcount(attacks), 4);
}

// ============================================================================
// King attacks
// ============================================================================

#[test]
fn test_king_attacks_center() {
    setup();
    let attacks = king_attacks(Square::E4);
    assert_eq!(popcount(attacks), 8);
}

#[test]
fn test_king_attacks_corner() {
    setup();
    let attacks = king_attacks(Square::A1);
    assert_eq!(popcount(attacks), 3);
    assert!(attacks & square_bb(Square::A2) != 0);
    assert!(attacks & square_bb(Square::B1) != 0);
    assert!(attacks & square_bb(Square::B2) != 0);
}

#[test]
fn test_king_attacks_edge() {
    setup();
    let attacks = king_attacks(Square::E1);
    assert_eq!(popcount(attacks), 5);
}

// ============================================================================
// Sliding piece attacks
// ============================================================================

#[test]
fn test_bishop_attacks_empty_board() {
    let attacks = bishop_attacks(Square::E4, 0);
    // E4 bishop on empty board: d3,c2,b1, f5,g6,h7, d5,c6,b7,a8, f3,g2,h1
    assert_eq!(popcount(attacks), 13);
}

#[test]
fn test_bishop_attacks_blocked() {
    let occupied = square_bb(Square::F5) | square_bb(Square::D3);
    let attacks = bishop_attacks(Square::E4, occupied);
    // Blocked by F5 (NE) and D3 (SW), but those squares are still in attacks
    assert!(attacks & square_bb(Square::F5) != 0);
    assert!(attacks & square_bb(Square::D3) != 0);
    assert!(attacks & square_bb(Square::G6) == 0); // Blocked by F5
    assert!(attacks & square_bb(Square::C2) == 0); // Blocked by D3
}

#[test]
fn test_rook_attacks_empty_board() {
    let attacks = rook_attacks(Square::E4, 0);
    // E4 rook on empty board: full file e + full rank 4, minus E4
    assert_eq!(popcount(attacks), 14);
}

#[test]
fn test_rook_attacks_blocked() {
    let occupied = square_bb(Square::E6) | square_bb(Square::C4);
    let attacks = rook_attacks(Square::E4, occupied);
    assert!(attacks & square_bb(Square::E6) != 0); // Blocker included
    assert!(attacks & square_bb(Square::E7) == 0); // Behind blocker
    assert!(attacks & square_bb(Square::C4) != 0); // Blocker included
    assert!(attacks & square_bb(Square::B4) == 0); // Behind blocker
}

#[test]
fn test_queen_attacks_is_bishop_or_rook() {
    let occupied = square_bb(Square::D5);
    let qa = queen_attacks(Square::E4, occupied);
    let ba = bishop_attacks(Square::E4, occupied);
    let ra = rook_attacks(Square::E4, occupied);
    assert_eq!(qa, ba | ra);
}

#[test]
fn test_rook_attacks_corner() {
    let attacks = rook_attacks(Square::A1, 0);
    assert_eq!(popcount(attacks), 14);
}

// ============================================================================
// Precalculated tables
// ============================================================================

#[test]
fn test_square_distance_table() {
    setup();
    unsafe {
        assert_eq!(SQUARE_DISTANCE[Square::A1 as usize][Square::A1 as usize], 0);
        assert_eq!(SQUARE_DISTANCE[Square::A1 as usize][Square::H8 as usize], 7);
        assert_eq!(SQUARE_DISTANCE[Square::E4 as usize][Square::F5 as usize], 1);
    }
}

#[test]
fn test_between_bb_aligned_squares() {
    setup();
    unsafe {
        // Between A1 and A4 should be A2, A3
        let between = BETWEEN_BB[Square::A1 as usize][Square::A4 as usize];
        assert!(between & square_bb(Square::A2) != 0);
        assert!(between & square_bb(Square::A3) != 0);
        assert_eq!(popcount(between), 2);
    }
}

#[test]
fn test_between_bb_non_aligned_is_zero() {
    setup();
    unsafe {
        // A1 and B3 are not aligned (not same rank, file, or diagonal)
        let between = BETWEEN_BB[Square::A1 as usize][Square::B3 as usize];
        assert_eq!(between, 0);
    }
}

#[test]
fn test_between_bb_adjacent_is_zero() {
    setup();
    unsafe {
        // Adjacent squares on same file: nothing between
        let between = BETWEEN_BB[Square::A1 as usize][Square::A2 as usize];
        assert_eq!(between, 0);
    }
}

#[test]
fn test_between_bb_diagonal() {
    setup();
    unsafe {
        let between = BETWEEN_BB[Square::A1 as usize][Square::D4 as usize];
        assert!(between & square_bb(Square::B2) != 0);
        assert!(between & square_bb(Square::C3) != 0);
        assert_eq!(popcount(between), 2);
    }
}

#[test]
fn test_line_bb_same_file() {
    setup();
    unsafe {
        let line = LINE_BB[Square::A1 as usize][Square::A4 as usize];
        // Should contain entire A file
        assert!(line & square_bb(Square::A1) != 0);
        assert!(line & square_bb(Square::A4) != 0);
        assert!(line & square_bb(Square::A8) != 0);
        assert!(line & square_bb(Square::B1) == 0);
    }
}

#[test]
fn test_line_bb_diagonal() {
    setup();
    unsafe {
        let line = LINE_BB[Square::A1 as usize][Square::H8 as usize];
        // Should contain full a1-h8 diagonal
        assert!(line & square_bb(Square::A1) != 0);
        assert!(line & square_bb(Square::D4) != 0);
        assert!(line & square_bb(Square::H8) != 0);
        assert_eq!(popcount(line), 8);
    }
}

#[test]
fn test_pseudo_attacks_bishop_center() {
    setup();
    unsafe {
        let attacks = PSEUDO_ATTACKS[PieceType::Bishop as usize][Square::E4 as usize];
        assert_eq!(popcount(attacks), 13);
    }
}

#[test]
fn test_pseudo_attacks_rook_center() {
    setup();
    unsafe {
        let attacks = PSEUDO_ATTACKS[PieceType::Rook as usize][Square::E4 as usize];
        assert_eq!(popcount(attacks), 14);
    }
}

#[test]
fn test_pseudo_attacks_queen_equals_bishop_or_rook() {
    setup();
    unsafe {
        let queen = PSEUDO_ATTACKS[PieceType::Queen as usize][Square::E4 as usize];
        let bishop = PSEUDO_ATTACKS[PieceType::Bishop as usize][Square::E4 as usize];
        let rook = PSEUDO_ATTACKS[PieceType::Rook as usize][Square::E4 as usize];
        assert_eq!(queen, bishop | rook);
    }
}

// ============================================================================
// Forward / Span bitboards
// ============================================================================

#[test]
fn test_forward_ranks_bb_white() {
    setup();
    let fwd = forward_ranks_bb(Color::White, Square::E4);
    // Ranks 5-8 should be set
    assert!(fwd & RANK_5_BB != 0);
    assert!(fwd & RANK_8_BB != 0);
    assert!(fwd & RANK_4_BB == 0); // Current rank not included
    assert!(fwd & RANK_1_BB == 0);
}

#[test]
fn test_forward_ranks_bb_black() {
    let fwd = forward_ranks_bb(Color::Black, Square::E5);
    // Ranks 1-4 should be set
    assert!(fwd & RANK_4_BB != 0);
    assert!(fwd & RANK_1_BB != 0);
    assert!(fwd & RANK_5_BB == 0);
}

#[test]
fn test_forward_file_bb() {
    setup();
    let fwd = forward_file_bb(Color::White, Square::E2);
    // E3 through E8
    assert!(fwd & square_bb(Square::E3) != 0);
    assert!(fwd & square_bb(Square::E8) != 0);
    assert!(fwd & square_bb(Square::E2) == 0);
    assert!(fwd & square_bb(Square::D3) == 0);
}

#[test]
fn test_passed_pawn_span() {
    setup();
    let span = passed_pawn_span(Color::White, Square::E4);
    // Columns D, E, F forward from rank 5
    assert!(span & square_bb(Square::D5) != 0);
    assert!(span & square_bb(Square::E5) != 0);
    assert!(span & square_bb(Square::F5) != 0);
    assert!(span & square_bb(Square::C5) == 0);
    assert!(span & square_bb(Square::E4) == 0);
}

#[test]
fn test_pawn_attack_span() {
    setup();
    let span = pawn_attack_span(Color::White, Square::E4);
    // Columns D, F forward from rank 5 (not E!)
    assert!(span & square_bb(Square::D5) != 0);
    assert!(span & square_bb(Square::F5) != 0);
    assert!(span & square_bb(Square::E5) == 0); // Own file excluded
}

#[test]
fn test_adjacent_files_bb() {
    let adj = adjacent_files_bb(Square::E4);
    assert!(adj & FILE_D_BB != 0);
    assert!(adj & FILE_F_BB != 0);
    assert!(adj & FILE_E_BB == 0);
    assert!(adj & FILE_C_BB == 0);
}

#[test]
fn test_adjacent_files_bb_a_file() {
    let adj = adjacent_files_bb(Square::A1);
    assert!(adj & FILE_B_BB != 0);
    assert!(adj & FILE_A_BB == 0);
    assert_eq!(popcount(adj & RANK_1_BB), 1); // Only B file on rank 1
}
