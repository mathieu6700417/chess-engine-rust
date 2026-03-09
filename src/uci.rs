// UCI protocol handler
// See docs/10_protocole_uci.md

use crate::types::*;

pub fn move_to_uci(m: Move) -> String {
    if m == Move::NONE || m == Move::NULL {
        return "0000".to_string();
    }

    let from = m.from_sq();
    let mut to = m.to_sq();

    // For castling, convert from internal representation (king->rook) to UCI standard (king->king_dest)
    if m.move_type() == MoveType::Castling {
        let kingside = to > from;
        to = if kingside {
            Square::new((from as u8 & 0x38) | 6) // G-file
        } else {
            Square::new((from as u8 & 0x38) | 2) // C-file
        };
    }

    let mut s = String::new();

    s.push((b'a' + from.file()) as char);
    s.push((b'1' + from.rank()) as char);
    s.push((b'a' + to.file()) as char);
    s.push((b'1' + to.rank()) as char);

    if m.move_type() == MoveType::Promotion {
        let promo = match m.promotion_type() {
            PieceType::Queen => 'q',
            PieceType::Rook => 'r',
            PieceType::Bishop => 'b',
            PieceType::Knight => 'n',
            _ => 'q',
        };
        s.push(promo);
    }

    s
}

pub fn uci_to_move(s: &str) -> Option<Move> {
    if s.len() < 4 { return None; }

    let chars: Vec<char> = s.chars().collect();
    let from_file = chars[0] as u8 - b'a';
    let from_rank = chars[1] as u8 - b'1';
    let to_file = chars[2] as u8 - b'a';
    let to_rank = chars[3] as u8 - b'1';

    if from_file > 7 || from_rank > 7 || to_file > 7 || to_rank > 7 {
        return None;
    }

    let from = Square::make(from_file, from_rank);
    let to = Square::make(to_file, to_rank);

    if chars.len() > 4 {
        let promo = match chars[4] {
            'q' => PieceType::Queen,
            'r' => PieceType::Rook,
            'b' => PieceType::Bishop,
            'n' => PieceType::Knight,
            _ => return None,
        };
        Some(Move::new_with_type(from, to, MoveType::Promotion, promo))
    } else {
        Some(Move::new(from, to))
    }
}

pub fn score_to_uci(score: Value) -> String {
    if score > VALUE_MATE_IN_MAX_PLY {
        format!("mate {}", (VALUE_MATE - score + 1) / 2)
    } else if score < VALUE_MATED_IN_MAX_PLY {
        format!("mate {}", -(VALUE_MATE + score) / 2)
    } else {
        format!("cp {}", score)
    }
}

pub fn parse_go(tokens: &[&str]) -> GoParams {
    let mut params = GoParams::default();
    let mut i = 0;

    while i < tokens.len() {
        match tokens[i] {
            "wtime" => { i += 1; params.wtime = tokens.get(i).and_then(|t| t.parse().ok()); }
            "btime" => { i += 1; params.btime = tokens.get(i).and_then(|t| t.parse().ok()); }
            "winc" => { i += 1; params.winc = tokens.get(i).and_then(|t| t.parse().ok()); }
            "binc" => { i += 1; params.binc = tokens.get(i).and_then(|t| t.parse().ok()); }
            "movestogo" => { i += 1; params.movestogo = tokens.get(i).and_then(|t| t.parse().ok()); }
            "depth" => { i += 1; params.depth = tokens.get(i).and_then(|t| t.parse().ok()); }
            "nodes" => { i += 1; params.nodes = tokens.get(i).and_then(|t| t.parse().ok()); }
            "movetime" => { i += 1; params.movetime = tokens.get(i).and_then(|t| t.parse().ok()); }
            "infinite" => params.infinite = true,
            "ponder" => params.ponder = true,
            "mate" => { i += 1; params.mate = tokens.get(i).and_then(|t| t.parse().ok()); }
            _ => {}
        }
        i += 1;
    }

    params
}

#[derive(Debug, Default)]
pub struct GoParams {
    pub wtime: Option<i64>,
    pub btime: Option<i64>,
    pub winc: Option<i64>,
    pub binc: Option<i64>,
    pub movestogo: Option<i32>,
    pub depth: Option<i32>,
    pub nodes: Option<u64>,
    pub movetime: Option<i64>,
    pub infinite: bool,
    pub ponder: bool,
    pub mate: Option<i32>,
}

pub const STARTPOS_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
