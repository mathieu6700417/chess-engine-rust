use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;

use chess_engine::bitboard;
use chess_engine::book::PolyglotBook;
use chess_engine::movegen;
use chess_engine::position::{self, Position};
use chess_engine::search::{self, SearchInfo, ThreadResult};
use chess_engine::threads;
use chess_engine::tt::TranspositionTable;
use chess_engine::types::*;
use chess_engine::uci::{self, move_to_uci, STARTPOS_FEN};
use chess_engine::zobrist::Zobrist;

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

struct Engine {
    pos: Position,
    tt: Arc<TranspositionTable>,
    num_threads: usize,
    stop: Arc<AtomicBool>,
    search_handle: Option<thread::JoinHandle<()>>,
    book: Option<PolyglotBook>,
    use_book: bool,
}

impl Engine {
    fn new() -> Self {
        let mut pos = Position::new();
        pos.set_fen(STARTPOS_FEN);

        // Try to load default opening book
        let book = match PolyglotBook::open("gm2001.bin") {
            Ok(b) => {
                eprintln!("info string Loaded default book gm2001.bin ({} entries)", b.entry_count());
                Some(b)
            }
            Err(_) => None,
        };

        Engine {
            pos,
            tt: Arc::new(TranspositionTable::new(16)),
            num_threads: 1,
            stop: Arc::new(AtomicBool::new(false)),
            search_handle: None,
            book,
            use_book: true,
        }
    }

    fn wait_for_search(&mut self) {
        if let Some(handle) = self.search_handle.take() {
            let _ = handle.join();
        }
    }

    fn go(&mut self, tokens: &[&str]) {
        // Wait for any previous search to finish
        self.wait_for_search();

        let params = uci::parse_go(tokens);

        // Try opening book first (not for infinite/depth/movetime analysis)
        if self.use_book && params.depth.is_none() && params.movetime.is_none() && !params.infinite {
            if let Some(ref book) = self.book {
                if let Some(book_move) = book.probe(&self.pos) {
                    println!("bestmove {}", move_to_uci(book_move));
                    let _ = io::stdout().flush();
                    return;
                }
            }
        }

        // Reset stop flag
        self.stop.store(false, Ordering::SeqCst);

        let stop = Arc::clone(&self.stop);
        let tt = Arc::clone(&self.tt);
        let pos = self.pos.clone();
        let num_threads = self.num_threads;

        // Prepare time management params for main thread
        let depth_limit = params.depth;
        let movetime = params.movetime;
        let infinite = params.infinite;
        let wtime = params.wtime;
        let btime = params.btime;
        let winc = params.winc;
        let binc = params.binc;
        let movestogo = params.movestogo;
        let ponder = params.ponder;
        let side_to_move = pos.side_to_move;
        let game_ply = pos.game_ply;

        tt.new_search();

        self.search_handle = Some(thread::spawn(move || {
            let mut worker_handles: Vec<thread::JoinHandle<ThreadResult>> = Vec::new();

            // Spawn worker threads (1..num_threads)
            for idx in 1..num_threads {
                let stop_w = Arc::clone(&stop);
                let tt_w = Arc::clone(&tt);
                let mut pos_w = pos.clone();

                let dl = depth_limit;

                worker_handles.push(thread::spawn(move || {
                    let mut info = SearchInfo::with_stop(stop_w);
                    if let Some(d) = dl {
                        info.depth_limit = d;
                    }
                    // Workers don't manage time; they run until stopped
                    search::iterative_deepening(&mut pos_w, &mut info, &tt_w, idx)
                }));
            }

            // Thread 0 (main search thread) runs here
            let mut info = SearchInfo::with_stop(Arc::clone(&stop));

            if let Some(d) = depth_limit {
                info.depth_limit = d;
            }

            if let Some(mt) = movetime {
                info.time_limit_ms = mt as u64;
            } else if !infinite {
                let (time, inc) = match side_to_move {
                    Color::White => (wtime, winc),
                    Color::Black => (btime, binc),
                };

                if let Some(time_ms) = time {
                    let inc_ms = inc.unwrap_or(0);
                    info.init_time_manager(time_ms, inc_ms, movestogo, game_ply, ponder);
                }
            }

            let mut main_pos = pos;
            let main_result = search::iterative_deepening(&mut main_pos, &mut info, &tt, 0);

            // Signal workers to stop
            stop.store(true, Ordering::SeqCst);

            // Collect worker results
            let mut all_results: Vec<ThreadResult> = Vec::with_capacity(num_threads);
            all_results.push(main_result);

            for handle in worker_handles {
                if let Ok(result) = handle.join() {
                    all_results.push(result);
                }
            }

            // Vote for best move
            let best_idx = if all_results.len() > 1 {
                threads::get_best_thread(&all_results)
            } else {
                0
            };

            let best_move = all_results[best_idx].best_move;
            println!("bestmove {}", move_to_uci(best_move));
            let _ = io::stdout().flush();
        }));
    }

    fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.wait_for_search();
    }
}

fn main() {
    // Initialize bitboard tables
    bitboard::init();

    // Initialize castling masks and cuckoo tables for repetition detection
    let z = Zobrist::new();
    position::init_position(&z);

    let mut engine = Engine::new();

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
                println!("option name Threads type spin default 1 min 1 max 1024");
                println!("option name OwnBook type check default true");
                println!("option name BookFile type string default gm2001.bin");
                println!("uciok");
                let _ = io::stdout().flush();
            }

            "isready" => {
                engine.wait_for_search();
                println!("readyok");
                let _ = io::stdout().flush();
            }

            "ucinewgame" => {
                engine.wait_for_search();
                engine.tt.clear();
                chess_engine::evaluate::clear_pawn_hash();
                chess_engine::evaluate::clear_eval_hash();
                engine.pos.set_fen(STARTPOS_FEN);
            }

            "position" => {
                position_command(&mut engine.pos, &tokens[1..]);
            }

            "go" => {
                engine.go(&tokens[1..]);
            }

            "stop" => {
                engine.stop();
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
                            engine.wait_for_search();
                            if let Ok(mb) = value.parse::<usize>() {
                                engine.tt = Arc::new(TranspositionTable::new(mb.clamp(1, 4096)));
                            }
                        }
                        "threads" => {
                            if let Ok(n) = value.parse::<usize>() {
                                engine.num_threads = n.clamp(1, 1024);
                            }
                        }
                        "ownbook" => {
                            engine.use_book = value.to_lowercase() == "true";
                        }
                        "bookfile" => {
                            match PolyglotBook::open(&value) {
                                Ok(book) => {
                                    eprintln!("info string Loaded book {} ({} entries)", value, book.entry_count());
                                    engine.book = Some(book);
                                }
                                Err(e) => {
                                    eprintln!("info string Failed to load book {}: {}", value, e);
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }

            "d" => {
                // Debug: display board
                print_board(&engine.pos);
            }

            "quit" => {
                engine.stop();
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
