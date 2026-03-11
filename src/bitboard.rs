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
// Bishop needs up to 1<<9 = 512 entries per square, total ~5248
// Rook needs up to 1<<12 = 4096 entries per square, total ~102400
static mut BISHOP_TABLE: [Bitboard; 0x1480] = [0; 0x1480];
static mut ROOK_TABLE: [Bitboard; 0x19000] = [0; 0x19000];

// Precomputed magic numbers from Stockfish
const ROOK_MAGICS_NUMBERS: [u64; 64] = [
    0x8a80104000800020, 0x140002000100040, 0x2801880a0017001, 0x100081001000420,
    0x200020010080420, 0x3001c0002010008, 0x8480008002000100, 0x2080088004402900,
    0x800098204000, 0x2024401000200040, 0x100802000801000, 0x120800800801000,
    0x208808088000400, 0x2802200800400, 0x2200800100020080, 0x801000060821100,
    0x80044006422000, 0x100808020004000, 0x12108a0010204200, 0x140848010000802,
    0x481828014002800, 0x8094004002004100, 0x4010040010010802, 0x20008806104,
    0x100400080208000, 0x2040002120081000, 0x21200680100081, 0x20100080080080,
    0x2000a00200410, 0x20080800400, 0x80088400100102, 0x80004600042881,
    0x4040008040800020, 0x440003000200801, 0x4200011004500, 0x188020010100100,
    0x14800401802800, 0x2080040080800200, 0x124080204001001, 0x200046502000484,
    0x480400080088020, 0x1000422010034000, 0x30200100110040, 0x100021010009,
    0x2002080100110004, 0x202008004008002, 0x20020004010100, 0x2048440040820001,
    0x101002200408200, 0x40802000401080, 0x4008142004410100, 0x2060820c0120200,
    0x1001004080100, 0x20c020080040080, 0x2935610830022400, 0x44440041009200,
    0x280001040802101, 0x2100190040002085, 0x80c0084100102001, 0x4024081001000421,
    0x20030a0244872, 0x12001008414402, 0x2006104900a0804, 0x1004081002402,
];

const BISHOP_MAGICS_NUMBERS: [u64; 64] = [
    0x89a1121896040240, 0x2004844802002010, 0x2068080051921000, 0x62880a0220200808,
    0x4042004000000, 0x100822020200011, 0xc00444222012000a, 0x28808801216001,
    0x400492088408100, 0x201c401040c0084, 0x840800910a0010, 0x82080240060,
    0x2000840504006000, 0x30010c4108405004, 0x1008005410080802, 0x8144042209100900,
    0x208081020014400, 0x4800201208ca00, 0xf18140408012008, 0x1004002802102001,
    0x841000820080811, 0x40200200a42008, 0x800054042000, 0x88010400410c9000,
    0x520040470104290, 0x1004040051500081, 0x2002081833080021, 0x400c00c010142,
    0x941408200c002000, 0x658810000806011, 0x188071040440a00, 0x4800000a02011c08,
    0x104c008080b40200, 0x209002050a040200, 0x2188028000450021, 0x1002021408010,
    0x84110100810400, 0x30800908100c, 0xc002204018004, 0x2001100000840,
    0x9220082001020040, 0x2004810502020, 0x40100100200a084, 0x100091008020a004,
    0x80004000200201, 0x3000004404080a, 0x4000800020a00, 0x2000100082000408,
    0x1000082004100, 0x20800c2080082, 0x891100202001028, 0x5408a00000090,
    0x2010008040080, 0x40204000808000, 0x4102000400090020, 0x2048a040200012,
    0x102001004400810, 0x20800800600080, 0x48010082440180, 0x4031004040400,
    0x8000010010a000, 0x8000010008400, 0x21082c00a03000, 0x108420100010,
];

// Number of relevant bits for each square for rook
const ROOK_BITS: [u32; 64] = [
    12, 11, 11, 11, 11, 11, 11, 12,
    11, 10, 10, 10, 10, 10, 10, 11,
    11, 10, 10, 10, 10, 10, 10, 11,
    11, 10, 10, 10, 10, 10, 10, 11,
    11, 10, 10, 10, 10, 10, 10, 11,
    11, 10, 10, 10, 10, 10, 10, 11,
    11, 10, 10, 10, 10, 10, 10, 11,
    12, 11, 11, 11, 11, 11, 11, 12,
];

// Number of relevant bits for each square for bishop
const BISHOP_BITS: [u32; 64] = [
    6, 5, 5, 5, 5, 5, 5, 6,
    5, 5, 5, 5, 5, 5, 5, 5,
    5, 5, 7, 7, 7, 7, 5, 5,
    5, 5, 7, 9, 9, 7, 5, 5,
    5, 5, 7, 9, 9, 7, 5, 5,
    5, 5, 7, 7, 7, 7, 5, 5,
    5, 5, 5, 5, 5, 5, 5, 5,
    6, 5, 5, 5, 5, 5, 5, 6,
];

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
        &BISHOP_MAGICS_NUMBERS,
        &BISHOP_BITS,
        true,
    );
    init_magics(
        &[(1i8, 0i8), (-1, 0), (0, 1), (0, -1)],
        &ROOK_MAGICS_NUMBERS,
        &ROOK_BITS,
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

fn init_magics(
    deltas: &[(i8, i8)],
    magic_numbers: &[u64; 64],
    bits: &[u32; 64],
    is_bishop: bool,
) {
    let mut offset = 0usize;
    for sq in 0..64u8 {
        let mask = if is_bishop { bishop_mask(sq) } else { rook_mask(sq) };
        let magic_num = magic_numbers[sq as usize];
        let shift = 64 - bits[sq as usize];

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

        // Enumerate all occupancies for this mask
        let occupancies = enumerate_occupancies(mask);
        for occ in &occupancies {
            let index = (occ.wrapping_mul(magic_num) >> shift) as usize;
            let attacks = sliding_attacks(Square::new(sq), *occ, deltas);
            unsafe {
                if is_bishop {
                    BISHOP_TABLE[offset + index] = attacks;
                } else {
                    ROOK_TABLE[offset + index] = attacks;
                }
            }
        }

        offset += 1 << bits[sq as usize];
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
    sliding_attacks(sq, occupied, &[(1, 1), (1, -1), (-1, 1), (-1, -1)])
}

pub fn rook_attacks(sq: Square, occupied: Bitboard) -> Bitboard {
    sliding_attacks(sq, occupied, &[(1, 0), (-1, 0), (0, 1), (0, -1)])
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
