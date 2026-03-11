// Bitboard representation and operations
// See docs/01_representation_du_plateau.md

use crate::types::*;

pub const FILE_A_BB: Bitboard = 0x0101010101010101;
pub const FILE_B_BB: Bitboard = FILE_A_BB << 1;
pub const FILE_C_BB: Bitboard = FILE_A_BB << 2;
pub const FILE_D_BB: Bitboard = FILE_A_BB << 3;
pub const FILE_E_BB: Bitboard = FILE_A_BB << 4;
pub const FILE_F_BB: Bitboard = FILE_A_BB << 5;
pub const FILE_G_BB: Bitboard = FILE_A_BB << 6;
pub const FILE_H_BB: Bitboard = FILE_A_BB << 7;

pub const RANK_1_BB: Bitboard = 0xFF;
pub const RANK_2_BB: Bitboard = RANK_1_BB << 8;
pub const RANK_3_BB: Bitboard = RANK_1_BB << 16;
pub const RANK_4_BB: Bitboard = RANK_1_BB << 24;
pub const RANK_5_BB: Bitboard = RANK_1_BB << 32;
pub const RANK_6_BB: Bitboard = RANK_1_BB << 40;
pub const RANK_7_BB: Bitboard = RANK_1_BB << 48;
pub const RANK_8_BB: Bitboard = RANK_1_BB << 56;

pub const QUEEN_SIDE: Bitboard = FILE_A_BB | FILE_B_BB | FILE_C_BB | FILE_D_BB;
pub const KING_SIDE: Bitboard = FILE_E_BB | FILE_F_BB | FILE_G_BB | FILE_H_BB;
pub const CENTER_FILES: Bitboard = FILE_C_BB | FILE_D_BB | FILE_E_BB | FILE_F_BB;

pub fn popcount(bb: Bitboard) -> u32 {
    bb.count_ones()
}

pub fn lsb(bb: Bitboard) -> u32 {
    debug_assert!(bb != 0);
    bb.trailing_zeros()
}

pub fn pop_lsb(bb: &mut Bitboard) -> Square {
    let idx = lsb(*bb);
    *bb &= *bb - 1;
    Square::new(idx as u8)
}

pub fn more_than_one(bb: Bitboard) -> bool {
    bb & bb.wrapping_sub(1) != 0
}

pub fn square_bb(sq: Square) -> Bitboard {
    1u64 << (sq as u8)
}

pub fn file_bb(sq: Square) -> Bitboard {
    FILE_A_BB << sq.file()
}

pub fn rank_bb(sq: Square) -> Bitboard {
    RANK_1_BB << (sq.rank() * 8)
}

pub const NORTH: i32 = 8;
pub const SOUTH: i32 = -8;
pub const EAST: i32 = 1;
pub const WEST: i32 = -1;
pub const NORTH_EAST: i32 = 9;
pub const NORTH_WEST: i32 = 7;
pub const SOUTH_EAST: i32 = -7;
pub const SOUTH_WEST: i32 = -9;

pub fn shift_north(bb: Bitboard) -> Bitboard {
    bb << 8
}

pub fn shift_south(bb: Bitboard) -> Bitboard {
    bb >> 8
}

pub fn shift_east(bb: Bitboard) -> Bitboard {
    (bb << 1) & !FILE_A_BB
}

pub fn shift_west(bb: Bitboard) -> Bitboard {
    (bb >> 1) & !FILE_H_BB
}

pub fn shift_north_east(bb: Bitboard) -> Bitboard {
    (bb << 9) & !FILE_A_BB
}

pub fn shift_north_west(bb: Bitboard) -> Bitboard {
    (bb << 7) & !FILE_H_BB
}

pub fn shift_south_east(bb: Bitboard) -> Bitboard {
    (bb >> 7) & !FILE_A_BB
}

pub fn shift_south_west(bb: Bitboard) -> Bitboard {
    (bb >> 9) & !FILE_H_BB
}

pub struct Magic {
    pub mask: Bitboard,
    pub magic: u64,
    pub shift: u32,
    pub offset: usize,
}

impl Magic {
    #[inline(always)]
    pub fn index(&self, occupied: Bitboard) -> usize {
        ((occupied & self.mask).wrapping_mul(self.magic) >> self.shift) as usize
    }
}

// Precalculated tables (to be initialized at startup)
pub static mut SQUARE_DISTANCE: [[u8; 64]; 64] = [[0; 64]; 64];
pub static mut BETWEEN_BB: [[Bitboard; 64]; 64] = [[0; 64]; 64];
pub static mut LINE_BB: [[Bitboard; 64]; 64] = [[0; 64]; 64];
pub static mut PSEUDO_ATTACKS: [[Bitboard; 64]; 8] = [[0; 64]; 8];
pub static mut PAWN_ATTACKS: [[Bitboard; 64]; 2] = [[0; 64]; 2];

// Magic bitboard tables for sliding piece attacks
static mut BISHOP_MAGICS: [Magic; 64] = {
    const EMPTY: Magic = Magic { mask: 0, magic: 0, shift: 0, offset: 0 };
    [EMPTY; 64]
};
static mut ROOK_MAGICS: [Magic; 64] = {
    const EMPTY: Magic = Magic { mask: 0, magic: 0, shift: 0, offset: 0 };
    [EMPTY; 64]
};
// Plain magics: each square gets 1<<popcount(mask) entries
// Bishop max popcount=9 → 4*512 + 24*128 + 24*32 + 12*64 = sum ≤ 5248
// Rook max popcount=12 → 4*4096 + 24*2048 + 24*1024 + 12*2048 ≤ 102400
static mut BISHOP_TABLE: [Bitboard; 0x1480] = [0; 0x1480];
static mut ROOK_TABLE: [Bitboard; 0x19000] = [0; 0x19000];


pub fn init() {
    // Initialize SQUARE_DISTANCE
    for s1 in 0..64u8 {
        for s2 in 0..64u8 {
            let sq1 = Square::new(s1);
            let sq2 = Square::new(s2);
            unsafe {
                SQUARE_DISTANCE[s1 as usize][s2 as usize] = square_distance(sq1, sq2);
            }
        }
    }

    // Initialize PAWN_ATTACKS
    for sq in 0..64u8 {
        let bb = 1u64 << sq;
        unsafe {
            PAWN_ATTACKS[Color::White as usize][sq as usize] =
                shift_north_east(bb) | shift_north_west(bb);
            PAWN_ATTACKS[Color::Black as usize][sq as usize] =
                shift_south_east(bb) | shift_south_west(bb);
        }
    }

    // Initialize PSEUDO_ATTACKS for knights and kings
    let knight_offsets: [(i8, i8); 8] = [
        (-2, -1), (-2, 1), (-1, -2), (-1, 2),
        (1, -2), (1, 2), (2, -1), (2, 1),
    ];
    let king_offsets: [(i8, i8); 8] = [
        (-1, -1), (-1, 0), (-1, 1), (0, -1),
        (0, 1), (1, -1), (1, 0), (1, 1),
    ];

    for sq in 0..64u8 {
        let file = (sq & 7) as i8;
        let rank = (sq >> 3) as i8;

        let mut knight_bb = 0u64;
        for (dr, df) in &knight_offsets {
            let r = rank + dr;
            let f = file + df;
            if (0..8).contains(&r) && (0..8).contains(&f) {
                knight_bb |= 1u64 << (r * 8 + f);
            }
        }
        unsafe {
            PSEUDO_ATTACKS[PieceType::Knight as usize][sq as usize] = knight_bb;
        }

        let mut king_bb = 0u64;
        for (dr, df) in &king_offsets {
            let r = rank + dr;
            let f = file + df;
            if (0..8).contains(&r) && (0..8).contains(&f) {
                king_bb |= 1u64 << (r * 8 + f);
            }
        }
        unsafe {
            PSEUDO_ATTACKS[PieceType::King as usize][sq as usize] = king_bb;
        }
    }

    // Initialize sliding piece attacks, BETWEEN_BB, LINE_BB
    for s1 in 0..64u8 {
        for s2 in 0..64u8 {
            let sq1 = Square::new(s1);
            let sq2 = Square::new(s2);
            let f1 = sq1.file() as i8;
            let r1 = sq1.rank() as i8;
            let f2 = sq2.file() as i8;
            let r2 = sq2.rank() as i8;

            let df = (f2 - f1).signum();
            let dr = (r2 - r1).signum();

            // Check if aligned (same rank, file, or diagonal)
            let aligned = f1 == f2 || r1 == r2
                || (f2 - f1).abs() == (r2 - r1).abs();

            if aligned && s1 != s2 {
                let mut between = 0u64;
                let mut f = f1 + df;
                let mut r = r1 + dr;
                while (f, r) != (f2, r2) {
                    between |= 1u64 << (r * 8 + f);
                    f += df;
                    r += dr;
                }
                unsafe {
                    BETWEEN_BB[s1 as usize][s2 as usize] = between;
                }

                // LINE_BB: full line through both squares
                let mut line = 1u64 << s1 | 1u64 << s2 | between;
                // Extend in both directions
                let mut f = f1 - df;
                let mut r = r1 - dr;
                while (0..8).contains(&f) && (0..8).contains(&r) {
                    line |= 1u64 << (r * 8 + f);
                    f -= df;
                    r -= dr;
                }
                let mut f = f2 + df;
                let mut r = r2 + dr;
                while (0..8).contains(&f) && (0..8).contains(&r) {
                    line |= 1u64 << (r * 8 + f);
                    f += df;
                    r += dr;
                }
                unsafe {
                    LINE_BB[s1 as usize][s2 as usize] = line;
                }
            }
        }
    }

    // Initialize sliding piece pseudo attacks (on empty board)
    for sq in 0..64u8 {
        let f = (sq & 7) as i8;
        let r = (sq >> 3) as i8;

        // Bishop
        let mut bishop_bb = 0u64;
        for (df, dr) in &[(1i8, 1i8), (1, -1), (-1, 1), (-1, -1)] {
            let mut cf = f + df;
            let mut cr = r + dr;
            while (0..8).contains(&cf) && (0..8).contains(&cr) {
                bishop_bb |= 1u64 << (cr * 8 + cf);
                cf += df;
                cr += dr;
            }
        }
        unsafe {
            PSEUDO_ATTACKS[PieceType::Bishop as usize][sq as usize] = bishop_bb;
        }

        // Rook
        let mut rook_bb = 0u64;
        for (df, dr) in &[(1i8, 0i8), (-1, 0), (0, 1), (0, -1)] {
            let mut cf = f + df;
            let mut cr = r + dr;
            while (0..8).contains(&cf) && (0..8).contains(&cr) {
                rook_bb |= 1u64 << (cr * 8 + cf);
                cf += df;
                cr += dr;
            }
        }
        unsafe {
            PSEUDO_ATTACKS[PieceType::Rook as usize][sq as usize] = rook_bb;
        }

        // Queen = Bishop | Rook
        unsafe {
            PSEUDO_ATTACKS[PieceType::Queen as usize][sq as usize] =
                PSEUDO_ATTACKS[PieceType::Bishop as usize][sq as usize]
                | PSEUDO_ATTACKS[PieceType::Rook as usize][sq as usize];
        }
    }

    // Initialize magic bitboard tables for bishops and rooks
    init_magics(
        &[(1i8, 1i8), (1, -1), (-1, 1), (-1, -1)],
        true,
    );
    init_magics(
        &[(1i8, 0i8), (-1, 0), (0, 1), (0, -1)],
        false,
    );
}

fn bishop_mask(sq: u8) -> Bitboard {
    let f = (sq & 7) as i8;
    let r = (sq >> 3) as i8;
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
}

fn rook_mask(sq: u8) -> Bitboard {
    let f = (sq & 7) as i8;
    let r = (sq >> 3) as i8;
    let mut mask = 0u64;
    // Horizontal
    for cf in 1..7i8 {
        if cf != f {
            mask |= 1u64 << (r * 8 + cf);
        }
    }
    // Vertical
    for cr in 1..7i8 {
        if cr != r {
            mask |= 1u64 << (cr * 8 + f);
        }
    }
    mask
}

/// Enumerate all subsets of a mask (Carry-Rippler)
fn enumerate_occupancies(mask: Bitboard) -> Vec<Bitboard> {
    let mut result = Vec::new();
    let mut subset: Bitboard = 0;
    loop {
        result.push(subset);
        subset = subset.wrapping_sub(mask) & mask;
        if subset == 0 {
            break;
        }
    }
    result
}

fn sparse_rand(state: &mut u64) -> u64 {
    // Generate sparse random number (few bits set) - good for magic candidates
    fn next(s: &mut u64) -> u64 {
        *s ^= *s >> 12;
        *s ^= *s << 25;
        *s ^= *s >> 27;
        s.wrapping_mul(2685821657736338717)
    }
    next(state) & next(state) & next(state)
}

fn find_magic(sq: u8, is_bishop: bool, deltas: &[(i8, i8)]) -> (u64, u32) {
    let mask = if is_bishop { bishop_mask(sq) } else { rook_mask(sq) };
    let bits = popcount(mask);
    let shift = 64 - bits;
    let n = 1usize << bits;
    let occupancies = enumerate_occupancies(mask);
    let attacks: Vec<Bitboard> = occupancies.iter()
        .map(|&occ| sliding_attacks(Square::new(sq), occ, deltas))
        .collect();

    let mut rng_state = (sq as u64 + 1).wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);

    loop {
        let magic = sparse_rand(&mut rng_state);
        if popcount((mask.wrapping_mul(magic)) >> 56) < 6 {
            continue;
        }

        let mut table = vec![0u64; n];
        let mut used = vec![false; n];
        let mut ok = true;
        for i in 0..occupancies.len() {
            let idx = ((occupancies[i].wrapping_mul(magic)) >> shift) as usize;
            if !used[idx] {
                used[idx] = true;
                table[idx] = attacks[i];
            } else if table[idx] != attacks[i] {
                ok = false;
                break;
            }
        }
        if ok {
            return (magic, shift);
        }
    }
}

fn init_magics(
    deltas: &[(i8, i8)],
    is_bishop: bool,
) {
    let mut offset = 0usize;
    for sq in 0..64u8 {
        let mask = if is_bishop { bishop_mask(sq) } else { rook_mask(sq) };
        let bits = popcount(mask);
        let (magic_num, shift) = find_magic(sq, is_bishop, deltas);

        unsafe {
            let m = if is_bishop {
                &mut BISHOP_MAGICS[sq as usize]
            } else {
                &mut ROOK_MAGICS[sq as usize]
            };
            m.mask = mask;
            m.magic = magic_num;
            m.shift = shift;
            m.offset = offset;
        }

        // Fill the attack table
        let occupancies = enumerate_occupancies(mask);
        for occ in &occupancies {
            let index = ((occ.wrapping_mul(magic_num)) >> shift) as usize;
            let attacks = sliding_attacks(Square::new(sq), *occ, deltas);
            unsafe {
                if is_bishop {
                    BISHOP_TABLE[offset + index] = attacks;
                } else {
                    ROOK_TABLE[offset + index] = attacks;
                }
            }
        }

        offset += 1 << bits;
    }
}

pub fn sliding_attacks(sq: Square, occupied: Bitboard, deltas: &[(i8, i8)]) -> Bitboard {
    let f = sq.file() as i8;
    let r = sq.rank() as i8;
    let mut attacks = 0u64;
    for (df, dr) in deltas {
        let mut cf = f + df;
        let mut cr = r + dr;
        while (0..8).contains(&cf) && (0..8).contains(&cr) {
            let bit = 1u64 << (cr * 8 + cf);
            attacks |= bit;
            if occupied & bit != 0 {
                break;
            }
            cf += df;
            cr += dr;
        }
    }
    attacks
}

pub fn bishop_attacks(sq: Square, occupied: Bitboard) -> Bitboard {
    unsafe {
        let m = &BISHOP_MAGICS[sq as u8 as usize];
        BISHOP_TABLE[m.offset + m.index(occupied)]
    }
}

pub fn rook_attacks(sq: Square, occupied: Bitboard) -> Bitboard {
    unsafe {
        let m = &ROOK_MAGICS[sq as u8 as usize];
        ROOK_TABLE[m.offset + m.index(occupied)]
    }
}

pub fn queen_attacks(sq: Square, occupied: Bitboard) -> Bitboard {
    bishop_attacks(sq, occupied) | rook_attacks(sq, occupied)
}

pub fn pawn_attacks(color: Color, sq: Square) -> Bitboard {
    unsafe { PAWN_ATTACKS[color as usize][sq as u8 as usize] }
}

pub fn knight_attacks(sq: Square) -> Bitboard {
    unsafe { PSEUDO_ATTACKS[PieceType::Knight as usize][sq as u8 as usize] }
}

pub fn king_attacks(sq: Square) -> Bitboard {
    unsafe { PSEUDO_ATTACKS[PieceType::King as usize][sq as u8 as usize] }
}

pub fn pseudo_attacks(pt: PieceType, sq: Square) -> Bitboard {
    unsafe { PSEUDO_ATTACKS[pt as usize][sq as u8 as usize] }
}

pub fn between_bb(s1: Square, s2: Square) -> Bitboard {
    unsafe { BETWEEN_BB[s1 as u8 as usize][s2 as u8 as usize] }
}

pub fn line_bb(s1: Square, s2: Square) -> Bitboard {
    unsafe { LINE_BB[s1 as u8 as usize][s2 as u8 as usize] }
}

pub fn aligned(s1: Square, s2: Square, s3: Square) -> bool {
    line_bb(s1, s2) & square_bb(s3) != 0
}

pub fn forward_ranks_bb(color: Color, sq: Square) -> Bitboard {
    match color {
        Color::White => !0u64 << ((sq.rank() + 1) * 8),
        Color::Black => {
            if sq.rank() == 0 { 0 } else { (1u64 << (sq.rank() * 8)) - 1 }
        }
    }
}

pub fn forward_file_bb(color: Color, sq: Square) -> Bitboard {
    forward_ranks_bb(color, sq) & file_bb(sq)
}

pub fn pawn_attack_span(color: Color, sq: Square) -> Bitboard {
    let adj = adjacent_files_bb(sq);
    forward_ranks_bb(color, sq) & adj
}

pub fn passed_pawn_span(color: Color, sq: Square) -> Bitboard {
    forward_ranks_bb(color, sq) & (file_bb(sq) | adjacent_files_bb(sq))
}

pub fn adjacent_files_bb(sq: Square) -> Bitboard {
    let f = file_bb(sq);
    shift_east(f) | shift_west(f)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_magic_bishop_vs_sliding() {
        init();
        for sq in 0..64u8 {
            let s = Square::new(sq);
            // Test with empty board
            let magic_result = bishop_attacks(s, 0);
            let slow_result = sliding_attacks(s, 0, &[(1, 1), (1, -1), (-1, 1), (-1, -1)]);
            assert_eq!(magic_result, slow_result, "Bishop mismatch on sq {} empty board", sq);
            // Test with some occupancy
            let occ = 0x00FF00FF00FF00FF;
            let magic_result = bishop_attacks(s, occ);
            let slow_result = sliding_attacks(s, occ, &[(1, 1), (1, -1), (-1, 1), (-1, -1)]);
            assert_eq!(magic_result, slow_result, "Bishop mismatch on sq {} with occ", sq);
        }
    }

    #[test]
    fn test_magic_rook_vs_sliding() {
        init();
        for sq in 0..64u8 {
            let s = Square::new(sq);
            let magic_result = rook_attacks(s, 0);
            let slow_result = sliding_attacks(s, 0, &[(1, 0), (-1, 0), (0, 1), (0, -1)]);
            assert_eq!(magic_result, slow_result, "Rook mismatch on sq {} empty board", sq);
            let occ = 0x00FF00FF00FF00FF;
            let magic_result = rook_attacks(s, occ);
            let slow_result = sliding_attacks(s, occ, &[(1, 0), (-1, 0), (0, 1), (0, -1)]);
            assert_eq!(magic_result, slow_result, "Rook mismatch on sq {} with occ", sq);
        }
    }
}
