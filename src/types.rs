// Core types for the chess engine

pub type Bitboard = u64;
pub type Key = u64;
pub type Value = i32;
pub type Depth = i32;
pub type Score = i32;

pub const MAX_PLY: i32 = 246;
pub const MAX_MOVES: usize = 256;

pub const VALUE_ZERO: Value = 0;
pub const VALUE_DRAW: Value = 0;
pub const VALUE_MATE: Value = 32000;
pub const VALUE_INFINITE: Value = 32001;
pub const VALUE_NONE: Value = 32002;
pub const VALUE_MATE_IN_MAX_PLY: Value = VALUE_MATE - MAX_PLY;
pub const VALUE_MATED_IN_MAX_PLY: Value = -VALUE_MATE + MAX_PLY;
pub const VALUE_TB: Value = VALUE_MATE_IN_MAX_PLY - 1;
pub const VALUE_TB_WIN_IN_MAX_PLY: Value = VALUE_TB - MAX_PLY;
pub const VALUE_TB_LOSS_IN_MAX_PLY: Value = -VALUE_TB + MAX_PLY;

pub const DEPTH_ENTRY_OFFSET: Depth = -7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Color {
    White = 0,
    Black = 1,
}

impl Color {
    pub fn opposite(self) -> Color {
        match self {
            Color::White => Color::Black,
            Color::Black => Color::White,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum PieceType {
    NoPieceType = 0,
    Pawn = 1,
    Knight = 2,
    Bishop = 3,
    Rook = 4,
    Queen = 5,
    King = 6,
    AllPieces = 7,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Piece {
    NoPiece = 0,
    WhitePawn = 1,
    WhiteKnight = 2,
    WhiteBishop = 3,
    WhiteRook = 4,
    WhiteQueen = 5,
    WhiteKing = 6,
    BlackPawn = 9,
    BlackKnight = 10,
    BlackBishop = 11,
    BlackRook = 12,
    BlackQueen = 13,
    BlackKing = 14,
}

impl Piece {
    pub fn piece_type(self) -> PieceType {
        match (self as u8) & 7 {
            0 => PieceType::NoPieceType,
            1 => PieceType::Pawn,
            2 => PieceType::Knight,
            3 => PieceType::Bishop,
            4 => PieceType::Rook,
            5 => PieceType::Queen,
            6 => PieceType::King,
            _ => PieceType::NoPieceType,
        }
    }

    pub fn color(self) -> Color {
        if (self as u8) < 8 { Color::White } else { Color::Black }
    }

    pub fn make(color: Color, pt: PieceType) -> Piece {
        let idx = (color as u8) * 8 + (pt as u8);
        unsafe { std::mem::transmute(idx) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Square {
    A1 = 0, B1, C1, D1, E1, F1, G1, H1,
    A2, B2, C2, D2, E2, F2, G2, H2,
    A3, B3, C3, D3, E3, F3, G3, H3,
    A4, B4, C4, D4, E4, F4, G4, H4,
    A5, B5, C5, D5, E5, F5, G5, H5,
    A6, B6, C6, D6, E6, F6, G6, H6,
    A7, B7, C7, D7, E7, F7, G7, H7,
    A8, B8, C8, D8, E8, F8, G8, H8,
    None = 64,
}

impl Square {
    pub fn new(idx: u8) -> Square {
        assert!(idx < 64);
        unsafe { std::mem::transmute(idx) }
    }

    pub fn file(self) -> u8 {
        (self as u8) & 7
    }

    pub fn rank(self) -> u8 {
        (self as u8) >> 3
    }

    pub fn make(file: u8, rank: u8) -> Square {
        assert!(file < 8 && rank < 8);
        Square::new(rank * 8 + file)
    }

    pub fn flip_rank(self) -> Square {
        Square::new((self as u8) ^ 56)
    }

    pub fn relative_rank(self, color: Color) -> u8 {
        match color {
            Color::White => self.rank(),
            Color::Black => 7 - self.rank(),
        }
    }
}

pub fn edge_distance(file: u8) -> u8 {
    std::cmp::min(file, 7 - file)
}

pub fn file_distance(s1: Square, s2: Square) -> u8 {
    (s1.file() as i8 - s2.file() as i8).unsigned_abs()
}

pub fn rank_distance(s1: Square, s2: Square) -> u8 {
    (s1.rank() as i8 - s2.rank() as i8).unsigned_abs()
}

pub fn square_distance(s1: Square, s2: Square) -> u8 {
    std::cmp::max(file_distance(s1, s2), rank_distance(s1, s2))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum MoveType {
    Normal = 0,
    Promotion = 1,
    EnPassant = 2,
    Castling = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Move(pub u16);

impl Move {
    pub const NONE: Move = Move(0);
    pub const NULL: Move = Move(65);

    pub fn new(from: Square, to: Square) -> Move {
        Move((from as u16) | ((to as u16) << 6))
    }

    pub fn new_with_type(from: Square, to: Square, mt: MoveType, promo: PieceType) -> Move {
        Move((from as u16) | ((to as u16) << 6) | ((mt as u16) << 12) | (((promo as u16) - (PieceType::Knight as u16)) << 14))
    }

    pub fn from_sq(self) -> Square {
        Square::new((self.0 & 0x3F) as u8)
    }

    pub fn to_sq(self) -> Square {
        Square::new(((self.0 >> 6) & 0x3F) as u8)
    }

    pub fn move_type(self) -> MoveType {
        unsafe { std::mem::transmute(((self.0 >> 12) & 3) as u8) }
    }

    pub fn promotion_type(self) -> PieceType {
        unsafe { std::mem::transmute(((self.0 >> 14) + PieceType::Knight as u16) as u8) }
    }

    pub fn raw(self) -> u16 {
        self.0
    }

    pub fn is_ok(self) -> bool {
        self.from_sq() != self.to_sq()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ExtMove {
    pub mv: Move,
    pub value: i32,
}

pub struct MoveList {
    moves: std::mem::MaybeUninit<[ExtMove; MAX_MOVES]>,
    pub len: usize,
}

impl MoveList {
    #[inline]
    pub fn new() -> Self {
        MoveList {
            moves: std::mem::MaybeUninit::uninit(),
            len: 0,
        }
    }

    #[inline]
    pub fn buf_mut(&mut self) -> &mut [ExtMove; MAX_MOVES] {
        unsafe { self.moves.assume_init_mut() }
    }

    #[inline]
    pub fn push(&mut self, em: ExtMove) {
        let idx = self.len;
        unsafe { self.moves.assume_init_mut()[idx] = em; }
        self.len += 1;
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    #[inline]
    pub fn pop(&mut self) {
        self.len -= 1;
    }

    #[inline]
    pub fn swap(&mut self, a: usize, b: usize) {
        self.buf_mut().swap(a, b);
    }

    #[inline]
    pub fn as_slice(&self) -> &[ExtMove] {
        unsafe { &self.moves.assume_init_ref()[..self.len] }
    }

    #[inline]
    pub fn as_mut_slice(&mut self) -> &mut [ExtMove] {
        let len = self.len;
        unsafe { &mut self.moves.assume_init_mut()[..len] }
    }
}

impl std::ops::Index<usize> for MoveList {
    type Output = ExtMove;
    #[inline]
    fn index(&self, idx: usize) -> &ExtMove { unsafe { &self.moves.assume_init_ref()[idx] } }
}

impl std::ops::IndexMut<usize> for MoveList {
    #[inline]
    fn index_mut(&mut self, idx: usize) -> &mut ExtMove { unsafe { &mut self.moves.assume_init_mut()[idx] } }
}

pub struct SmallMoveList {
    moves: std::mem::MaybeUninit<[ExtMove; 64]>,
    pub len: usize,
}

impl SmallMoveList {
    #[inline]
    pub fn new() -> Self {
        SmallMoveList {
            moves: std::mem::MaybeUninit::uninit(),
            len: 0,
        }
    }

    #[inline]
    pub fn push(&mut self, em: ExtMove) {
        let idx = self.len;
        unsafe { self.moves.assume_init_mut()[idx] = em; }
        self.len += 1;
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }
}

impl std::ops::Index<usize> for SmallMoveList {
    type Output = ExtMove;
    #[inline]
    fn index(&self, idx: usize) -> &ExtMove { unsafe { &self.moves.assume_init_ref()[idx] } }
}

impl std::ops::IndexMut<usize> for SmallMoveList {
    #[inline]
    fn index_mut(&mut self, idx: usize) -> &mut ExtMove { unsafe { &mut self.moves.assume_init_mut()[idx] } }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Bound {
    None = 0,
    Upper = 1,
    Lower = 2,
    Exact = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum GenType {
    Captures,
    Quiets,
    Evasions,
    NonEvasions,
    Legal,
}

pub const PIECE_VALUE_MG: [Value; 7] = [0, 136, 786, 814, 1263, 2534, 0];
pub const PIECE_VALUE_EG: [Value; 7] = [0, 222, 830, 898, 1354, 2681, 0];

pub fn make_score(mg: i16, eg: i16) -> Score {
    ((eg as u16 as u32) << 16) as i32 + mg as i32
}

pub fn mg_value(s: Score) -> i16 {
    s as i16
}

pub fn eg_value(s: Score) -> i16 {
    ((s as u32).wrapping_add(0x8000) >> 16) as i16
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CastlingRights(pub u8);

impl CastlingRights {
    pub const NONE: CastlingRights = CastlingRights(0);
    pub const WHITE_OO: CastlingRights = CastlingRights(1);
    pub const WHITE_OOO: CastlingRights = CastlingRights(2);
    pub const BLACK_OO: CastlingRights = CastlingRights(4);
    pub const BLACK_OOO: CastlingRights = CastlingRights(8);
    pub const WHITE_BOTH: CastlingRights = CastlingRights(3);
    pub const BLACK_BOTH: CastlingRights = CastlingRights(12);
    pub const ALL: CastlingRights = CastlingRights(15);

    pub fn has(self, other: CastlingRights) -> bool {
        (self.0 & other.0) != 0
    }
}
