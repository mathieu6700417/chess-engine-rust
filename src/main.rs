use std::io::{self, BufRead, Write};

use chess_engine::bitboard;
use chess_engine::movegen;
use chess_engine::position::Position;
use chess_engine::search::{self, SearchInfo};
use chess_engine::tt::TranspositionTable;
use chess_engine::types::*;
use chess_engine::uci::{self, move_to_uci, STARTPOS_FEN};

fn find_move(pos: &Position, uci_str: &str) -> Option<Move> {
    let mut moves = Vec::new();
    movegen::generate_legal(pos, &mut moves);

    for em in &moves {
        if move_to_uci(em.mv) == uci_str {
            return Some(em.mv);
        }
    }
    None
}

fn position_command(pos: &mut Position, tokens: &[&str]) {
    let mut idx = 0;

    if idx >= tokens.len() {
        return;
    }

    if tokens[idx] == "startpos" {
        pos.set_fen(STARTPOS_FEN);
        idx += 1;
    } else if tokens[idx] == "fen" {
        idx += 1;
        // Collect FEN tokens (up to "moves" keyword or end)
        let mut fen_parts = Vec::new();
        while idx < tokens.len() && tokens[idx] != "moves" {
            fen_parts.push(tokens[idx]);
            idx += 1;
        }
        let fen = fen_parts.join(" ");
        pos.set_fen(&fen);
    }

    // Apply moves if present
    if idx < tokens.len() && tokens[idx] == "moves" {
        idx += 1;
        while idx < tokens.len() {
            if let Some(m) = find_move(pos, tokens[idx]) {
                pos.do_move(m);
            }
            idx += 1;
        }
    }
}

fn go_command(pos: &mut Position, tokens: &[&str], tt: &mut TranspositionTable) {
    let params = uci::parse_go(tokens);
    let mut info = SearchInfo::new();

    // Set depth limit
    if let Some(d) = params.depth {
        info.depth_limit = d;
    }

    // Set time limit
    if let Some(mt) = params.movetime {
        info.time_limit_ms = mt as u64;
    } else if !params.infinite {
        let (time, inc) = match pos.side_to_move {
            Color::White => (params.wtime, params.winc),
            Color::Black => (params.btime, params.binc),
        };

        if let Some(time_ms) = time {
            let inc_ms = inc.unwrap_or(0);
            let ply = pos.game_ply;
            info.init_time_manager(time_ms, inc_ms, params.movestogo, ply, params.ponder);
        }
    }

    let best_move = search::iterative_deepening(pos, &mut info, tt);
    println!("bestmove {}", move_to_uci(best_move));
    let _ = io::stdout().flush();
}

fn main() {
    // Initialize bitboard tables
    bitboard::init();

    let mut pos = Position::new();
    pos.set_fen(STARTPOS_FEN);

    let mut tt = TranspositionTable::new(16); // 16 MB default

    let stdin = io::stdin();
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };

        let line = line.trim().to_string();
        if line.is_empty() {
            continue;
        }

        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.is_empty() {
            continue;
        }

        match tokens[0] {
            "uci" => {
                println!("id name RustChess");
                println!("id author Chess Engine Project");
                println!();
                println!("option name Hash type spin default 16 min 1 max 4096");
                println!("option name Threads type spin default 1 min 1 max 1");
                println!("uciok");
                let _ = io::stdout().flush();
            }

            "isready" => {
                println!("readyok");
                let _ = io::stdout().flush();
            }

            "ucinewgame" => {
                tt.clear();
                pos.set_fen(STARTPOS_FEN);
            }

            "position" => {
                position_command(&mut pos, &tokens[1..]);
            }

            "go" => {
                go_command(&mut pos, &tokens[1..], &mut tt);
            }

            "stop" => {
                // In single-threaded mode, stop is handled inline
            }

            "setoption" => {
                // Parse "setoption name X value Y"
                if let (Some(name_idx), Some(val_idx)) = (
                    tokens.iter().position(|&t| t == "name"),
                    tokens.iter().position(|&t| t == "value"),
                ) {
                    let name = tokens[name_idx + 1..val_idx].join(" ").to_lowercase();
                    let value = tokens[val_idx + 1..].join(" ");

                    match name.as_str() {
                        "hash" => {
                            if let Ok(mb) = value.parse::<usize>() {
                                tt = TranspositionTable::new(mb.max(1).min(4096));
                            }
                        }
                        _ => {}
                    }
                }
            }

            "d" => {
                // Debug: display board
                print_board(&pos);
            }

            "quit" => {
                break;
            }

            _ => {}
        }
    }
}

fn print_board(pos: &Position) {
    println!();
    for rank in (0..8).rev() {
        print!(" {} ", rank + 1);
        for file in 0..8 {
            let sq = Square::new(rank * 8 + file);
            let pc = pos.piece_on(sq);
            let ch = match pc {
                Piece::WhitePawn => 'P',
                Piece::WhiteKnight => 'N',
                Piece::WhiteBishop => 'B',
                Piece::WhiteRook => 'R',
                Piece::WhiteQueen => 'Q',
                Piece::WhiteKing => 'K',
                Piece::BlackPawn => 'p',
                Piece::BlackKnight => 'n',
                Piece::BlackBishop => 'b',
                Piece::BlackRook => 'r',
                Piece::BlackQueen => 'q',
                Piece::BlackKing => 'k',
                _ => '.',
            };
            print!("{} ", ch);
        }
        println!();
    }
    println!("   a b c d e f g h");
    println!();
    let side = match pos.side_to_move {
        Color::White => "White",
        Color::Black => "Black",
    };
    println!("Side to move: {}", side);
    println!();
}
