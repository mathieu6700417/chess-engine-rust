// Texel Tuning Binary
//
// Usage: cargo run --release --bin tune -- <epd_file> [options]
//
// EPD format: <fen> c9 "1.0";  (white win)
//             <fen> c9 "0.5";  (draw)
//             <fen> c9 "0.0";  (black win)
//
// Also supports: [1-0], [0-1], [1/2-1/2] result tags.
//
// The tuner uses coordinate descent to optimize all evaluation parameters
// to minimize the mean squared error between sigmoid(eval) and game result.
// After optimization, it outputs Rust code ready to paste into evaluate.rs.

use std::env;
use std::fs;
use std::io::{BufRead, BufReader};
use std::time::Instant;

use rayon::prelude::*;

use chess_engine::bitboard::{self, *};
use chess_engine::evaluate;
use chess_engine::position::{self, Position};
use chess_engine::tune::*;
use chess_engine::types::*;
use chess_engine::zobrist::Zobrist;

// ============================================================================
// Tuning entry: a position + game result
// ============================================================================

struct TuneEntry {
    fen: String,
    result: f64, // 1.0 = white win, 0.5 = draw, 0.0 = black win
}

// ============================================================================
// Sigmoid and loss functions
// ============================================================================

fn sigmoid(eval: f64, k: f64) -> f64 {
    1.0 / (1.0 + (-k * eval / 400.0).exp())
}

fn compute_loss(entries: &[TuneEntry], k: f64) -> f64 {
    // Single-threaded: evaluate::evaluate() uses UnsafeCell pawn hash table
    let mut total = 0.0;
    for entry in entries {
        let mut pos = Position::new();
        pos.set_fen(&entry.fen);
        let raw = evaluate::evaluate(&pos) as f64;
        let eval = if pos.side_to_move == Color::White { raw } else { -raw };
        let predicted = sigmoid(eval, k);
        let diff = predicted - entry.result;
        total += diff * diff;
    }
    total / entries.len() as f64
}

/// Evaluate all positions and cache the evals. Returns MSE loss.
fn compute_loss_cached(evals: &[f64], results: &[f64], k: f64) -> f64 {
    let n = evals.len() as f64;
    let mut total = 0.0;
    for i in 0..evals.len() {
        let predicted = sigmoid(evals[i], k);
        let diff = predicted - results[i];
        total += diff * diff;
    }
    total / n
}

// ============================================================================
// Find optimal K (sigmoid scaling constant)
// ============================================================================

fn find_optimal_k(entries: &[TuneEntry]) -> f64 {
    eprintln!("Finding optimal K...");
    let mut best_k = 1.0;
    let mut best_loss = f64::MAX;

    // Coarse search
    let mut k = 0.1;
    while k <= 3.0 {
        let loss = compute_loss(entries, k);
        if loss < best_loss {
            best_loss = loss;
            best_k = k;
        }
        k += 0.1;
    }

    // Fine search around best
    let lo = (best_k - 0.1).max(0.01);
    let hi = best_k + 0.1;
    let mut k = lo;
    while k <= hi {
        let loss = compute_loss(entries, k);
        if loss < best_loss {
            best_loss = loss;
            best_k = k;
        }
        k += 0.01;
    }

    eprintln!("Optimal K = {:.4}, MSE = {:.8}", best_k, best_loss);
    best_k
}

// ============================================================================
// Load EPD file
// ============================================================================

fn load_epd(path: &str) -> Vec<TuneEntry> {
    let file = fs::File::open(path).unwrap_or_else(|_| panic!("Cannot open EPD file: {}", path));
    let reader = BufReader::new(file);
    let mut entries = Vec::new();

    for line in reader.lines() {
        let line = line.unwrap();
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        // Try to parse result
        let result = if let Some(r) = parse_result_c9(line) {
            r
        } else if let Some(r) = parse_result_bracket(line) {
            r
        } else {
            eprintln!("WARNING: Cannot parse result from line: {}", line);
            continue;
        };

        // Extract FEN (first 4-6 space-separated tokens before c9 or [)
        let fen = extract_fen(line);
        if fen.is_empty() {
            continue;
        }

        entries.push(TuneEntry { fen, result });
    }

    eprintln!("Loaded {} positions from {}", entries.len(), path);
    entries
}

fn parse_result_c9(line: &str) -> Option<f64> {
    // Format: ... c9 "1.0"; or c9 "0.5"; or c9 "0.0";
    if let Some(idx) = line.find("c9 \"") {
        let rest = &line[idx + 4..];
        if let Some(end) = rest.find('"') {
            let val = &rest[..end];
            return val.parse::<f64>().ok();
        }
    }
    None
}

fn parse_result_bracket(line: &str) -> Option<f64> {
    if line.contains("[1-0]") || line.contains("\"1-0\"") {
        Some(1.0)
    } else if line.contains("[0-1]") || line.contains("\"0-1\"") {
        Some(0.0)
    } else if line.contains("[1/2-1/2]") || line.contains("\"1/2-1/2\"") {
        Some(0.5)
    } else {
        None
    }
}

fn extract_fen(line: &str) -> String {
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() < 4 {
        return String::new();
    }

    // FEN is typically: piece_placement side_to_move castling en_passant [halfmove] [fullmove]
    // We need at least 4 parts. Stop at c9, bm, or [ or "
    let mut fen_parts = Vec::new();
    for (i, &part) in parts.iter().enumerate() {
        if part == "c9" || part == "bm" || part.starts_with('[') || part.starts_with('"') {
            break;
        }
        fen_parts.push(part);
        if i >= 5 { break; } // max 6 FEN fields
    }

    // Ensure at least 4 fields, pad halfmove/fullmove if missing
    if fen_parts.len() < 4 {
        return String::new();
    }
    while fen_parts.len() < 6 {
        if fen_parts.len() == 4 { fen_parts.push("0"); }
        else { fen_parts.push("1"); }
    }

    fen_parts.join(" ")
}

// ============================================================================
// Evaluate positions with current engine evaluate()
// ============================================================================

fn evaluate_all(entries: &[TuneEntry]) -> Vec<f64> {
    // Single-threaded: evaluate::evaluate() uses UnsafeCell pawn hash table
    entries.iter().map(|e| {
        let mut pos = Position::new();
        pos.set_fen(&e.fen);
        let raw = evaluate::evaluate(&pos) as f64;
        if pos.side_to_move == Color::White { raw } else { -raw }
    }).collect()
}

// ============================================================================
// Apply params to evaluate.rs globals and re-evaluate
//
// Since we cannot easily modify const values at runtime, we use a different
// approach: we compute the eval delta caused by changing a parameter.
//
// For a linear parameter P used with coefficient C:
//   eval_new = eval_old + C * (P_new - P_old)
//
// We extract coefficients by evaluating each position once with the default
// params, then for each parameter, we know how it contributes.
//
// For Score-based params (mg/eg pair), the contribution to the final eval is:
//   contribution = coeff_mg * param_mg * phase/128 + coeff_eg * param_eg * (128-phase)/128
//
// However, since the eval has non-linear elements (king danger squared, etc.),
// we use a simpler approach: just call evaluate() for each param change.
//
// OPTIMIZATION: Since calling evaluate() for every param*position is too slow
// (758 params * 100K positions), we batch by using the engine's evaluate
// directly and only re-evaluate when a param actually changes and improves.
// ============================================================================

// ============================================================================
// Coordinate Descent Optimizer
// ============================================================================

fn coordinate_descent(
    entries: &[TuneEntry],
    params: &mut EvalParams,
    k: f64,
    max_epochs: usize,
    output_file: Option<&str>,
) {
    let n = params.len();

    // Initial evaluation using evaluate_with_params (same function used during optimization)
    eprintln!("Computing initial evaluations for {} positions...", entries.len());
    let results: Vec<f64> = entries.iter().map(|e| e.result).collect();

    let initial_loss = evaluate_and_loss_with_params(entries, params, &results, k);
    eprintln!("Initial loss (evaluate_with_params): {:.8}", initial_loss);

    // Also show engine's eval loss for comparison
    let engine_evals = evaluate_all(entries);
    let engine_loss = compute_loss_cached(&engine_evals, &results, k);
    eprintln!("Engine eval loss (for reference):    {:.8}", engine_loss);

    // Since we cannot modify the engine's consts at runtime, we use a
    // perturbation approach: for each parameter, estimate its gradient
    // numerically by computing the eval change.
    //
    // For efficiency, we compute approximate gradients using the linear
    // relationship between params and eval (which holds for most params).
    //
    // Strategy: local search with adaptive step size per parameter.
    let mut best_params = params.clone();
    let mut best_loss = initial_loss;
    let mut deltas = vec![1.0f64; n];
    let mut improved_count;

    for epoch in 0..max_epochs {
        improved_count = 0;
        let epoch_start = Instant::now();

        #[allow(clippy::needless_range_loop)]
        for i in 0..n {
            let current = best_params.get(i);
            let delta = deltas[i];

            // Skip parameters that are inherently zero (unused slots)
            if is_fixed_param(i) {
                continue;
            }

            // Try +delta
            best_params.set(i, current + delta);
            let loss_plus = evaluate_and_loss_with_params(entries, &best_params, &results, k);

            if loss_plus < best_loss - 1e-12 {
                best_loss = loss_plus;
                improved_count += 1;
                deltas[i] = (delta * 1.2).min(50.0); // grow step
                continue; // keep the change
            }

            // Try -delta
            best_params.set(i, current - delta);
            let loss_minus = evaluate_and_loss_with_params(entries, &best_params, &results, k);

            if loss_minus < best_loss - 1e-12 {
                best_loss = loss_minus;
                improved_count += 1;
                deltas[i] = (delta * 1.2).min(50.0);
                continue;
            }

            // Neither improved, restore and shrink step
            best_params.set(i, current);
            deltas[i] = (delta * 0.75).max(0.1);
        }

        let elapsed = epoch_start.elapsed();
        eprintln!(
            "Epoch {}: loss = {:.8}, improved {} params, elapsed {:.1}s",
            epoch + 1, best_loss, improved_count, elapsed.as_secs_f64()
        );

        // Write intermediate results
        if let Some(path) = output_file {
            let code = best_params.generate_rust_code();
            fs::write(path, &code).ok();
        }

        // Check convergence
        if improved_count == 0 {
            // Shrink all deltas and try again
            let mut any_above_min = false;
            for d in deltas.iter_mut() {
                *d = (*d * 0.5).max(0.1);
                if *d > 0.15 { any_above_min = true; }
            }
            if !any_above_min {
                eprintln!("Converged at epoch {}", epoch + 1);
                break;
            }
        }
    }

    *params = best_params;
}

/// Check if a parameter index should be kept fixed (unused slots like
/// piece type 0/6 in threat tables, rank 0/7 in passed, etc.)
fn is_fixed_param(idx: usize) -> bool {
    // Passed rank indices 0,1 (rank 0 and rank 1 = no passed pawns there)
    if idx == IDX_PASSED_RANK || idx == IDX_PASSED_RANK + 1 {
        return true; // rank 0 mg
    }
    if idx == IDX_PASSED_RANK + 2 || idx == IDX_PASSED_RANK + 3 {
        return true; // rank 1 mg/eg
    }

    // Threat by minor/rook for NoPieceType (idx 0) and King (idx 6) are always 0
    if (IDX_THREAT_BY_MINOR..IDX_THREAT_BY_MINOR + 2).contains(&idx) { return true; }
    if (IDX_THREAT_BY_MINOR + 12..IDX_THREAT_BY_MINOR + 14).contains(&idx) { return true; }
    if (IDX_THREAT_BY_ROOK..IDX_THREAT_BY_ROOK + 2).contains(&idx) { return true; }
    if (IDX_THREAT_BY_ROOK + 12..IDX_THREAT_BY_ROOK + 14).contains(&idx) { return true; }

    // Connected rank 0 and 7 are always 0
    if idx == IDX_CONNECTED || idx == IDX_CONNECTED + 7 { return true; }

    false
}

/// Evaluate all positions with modified params and compute loss.
/// This rebuilds positions and calls evaluate() - the params need to be
/// applied to the engine first.
///
/// Since we can't modify consts at runtime, we use a hybrid approach:
/// apply the param deltas to the PSQ and piece value tables, then
/// recompute the eval from scratch using our own simplified evaluator.
fn evaluate_and_loss_with_params(
    entries: &[TuneEntry],
    params: &EvalParams,
    results: &[f64],
    k: f64,
) -> f64 {
    let n = entries.len() as f64;
    let total: f64 = entries.par_iter().enumerate().map(|(i, entry)| {
        let mut pos = Position::new();
        pos.set_fen(&entry.fen);
        let raw = evaluate_with_params(&pos, params);
        // Convert to White's perspective (results are always White-relative)
        let eval = if pos.side_to_move == Color::White { raw } else { -raw };
        let predicted = sigmoid(eval, k);
        let diff = predicted - results[i];
        diff * diff
    }).sum();
    total / n
}

// ============================================================================
// Simplified evaluation using EvalParams
//
// This mirrors the core logic of evaluate.rs but reads from EvalParams.
// It covers: PSQ + material, imbalance, pawn structure, mobility,
// king safety, threats, passed pawns, winnable, tempo.
// ============================================================================

fn evaluate_with_params(pos: &Position, params: &EvalParams) -> f64 {
    let p = &params.params;

    // Phase computation (using piece values from params)
    let npm_w = compute_npm_params(pos, Color::White, params);
    let npm_b = compute_npm_params(pos, Color::Black, params);

    let midgame_limit = 15258i32;
    let endgame_limit = 3915i32;
    let npm_total = (npm_w + npm_b).clamp(endgame_limit, midgame_limit);
    let phase = ((npm_total - endgame_limit) * 128) / (midgame_limit - endgame_limit);

    // 1. PSQ score + piece values
    let (mut mg, mut eg) = psq_score_params(pos, params);

    // 2. Imbalance (uses fixed Stockfish polynomial - not tuned here for simplicity)
    let imb = imbalance_total_fixed(pos);
    mg += imb;
    eg += imb;

    // 3. Pawn evaluation
    let pawn_info = evaluate_pawns_params(pos, params);
    mg += pawn_info.score_mg;
    eg += pawn_info.score_eg;

    // King endgame penalty
    for &us in &[Color::White, Color::Black] {
        let ksq = pos.king_square(us);
        let our_pawns = pos.pieces(us, PieceType::Pawn);
        if our_pawns != 0 {
            let mut min_dist = 6u8;
            let mut pawns = our_pawns;
            while pawns != 0 {
                let psq = pop_lsb(&mut pawns);
                let d = square_distance(ksq, psq);
                if d < min_dist { min_dist = d; }
            }
            let penalty = -(16 * min_dist as i32);
            if us == Color::White {
                eg += penalty;
            } else {
                eg -= penalty;
            }
        }
    }

    // 4. Initialize eval info for pieces/king/threats
    let mut ei = init_eval_info_simple(pos, &pawn_info);

    // 5. Pieces + mobility
    let (pieces_mg, pieces_eg) = evaluate_pieces_params(pos, &mut ei, &pawn_info, params);
    mg += pieces_mg;
    eg += pieces_eg;

    // 6. Mobility
    mg += ei.mobility_mg[0] - ei.mobility_mg[1];
    eg += ei.mobility_eg[0] - ei.mobility_eg[1];

    // 7. King safety
    for &us in &[Color::White, Color::Black] {
        let (kmg, keg) = evaluate_king_params(pos, &ei, &pawn_info, us, params);
        if us == Color::White {
            mg += kmg; eg += keg;
        } else {
            mg -= kmg; eg -= keg;
        }
    }

    // 8. Passed pawns
    for &us in &[Color::White, Color::Black] {
        let (pmg, peg) = evaluate_passed_params(pos, &ei, &pawn_info, us, params);
        if us == Color::White {
            mg += pmg; eg += peg;
        } else {
            mg -= pmg; eg -= peg;
        }
    }

    // 9. Threats
    for &us in &[Color::White, Color::Black] {
        let (tmg, teg) = evaluate_threats_params(pos, &ei, &pawn_info, us, params);
        if us == Color::White {
            mg += tmg; eg += teg;
        } else {
            mg -= tmg; eg -= teg;
        }
    }

    // 10. Winnable (simplified - use fixed coefficients)
    let v = winnable_simple(pos, &pawn_info, mg, eg, phase);

    // 11. Granularity
    let v = (v / 16) * 16;

    // 12. Tempo
    let tempo = p[IDX_TEMPO] as i32;
    let v = if pos.side_to_move == Color::White { v } else { -v };
    let v = v + tempo;

    // 13. 50-move dampening
    let v = v * (100 - pos.state().rule50) / 100;

    v as f64
}

fn compute_npm_params(pos: &Position, color: Color, params: &EvalParams) -> i32 {
    let c = color as usize;
    let p = &params.params;
    pos.piece_count[c][PieceType::Knight as usize] as i32 * p[IDX_PIECE_VALUES + 2] as i32
        + pos.piece_count[c][PieceType::Bishop as usize] as i32 * p[IDX_PIECE_VALUES + 4] as i32
        + pos.piece_count[c][PieceType::Rook as usize] as i32 * p[IDX_PIECE_VALUES + 6] as i32
        + pos.piece_count[c][PieceType::Queen as usize] as i32 * p[IDX_PIECE_VALUES + 8] as i32
}

fn psq_score_params(pos: &Position, params: &EvalParams) -> (i32, i32) {
    let p = &params.params;
    let mut mg = 0i32;
    let mut eg = 0i32;

    for sq_idx in 0..64u8 {
        let pc = pos.piece_on(Square::new(sq_idx));
        if pc == Piece::NoPiece { continue; }

        let pt = pc.piece_type();
        let color = pc.color();
        let sq = if color == Color::White { Square::new(sq_idx) } else { Square::new(sq_idx ^ 56) };
        let rank = sq.rank() as usize;
        let file = sq.file();
        let ed = edge_distance(file) as usize;
        let sign = if color == Color::White { 1 } else { -1 };

        // Piece value
        let pv_idx = match pt {
            PieceType::Pawn => 0,
            PieceType::Knight => 1,
            PieceType::Bishop => 2,
            PieceType::Rook => 3,
            PieceType::Queen => 4,
            _ => continue, // king has no piece value
        };

        if pt != PieceType::King {
            mg += sign * p[IDX_PIECE_VALUES + pv_idx * 2] as i32;
            eg += sign * p[IDX_PIECE_VALUES + pv_idx * 2 + 1] as i32;
        }

        // Positional bonus
        match pt {
            PieceType::Knight => {
                let idx = IDX_KNIGHT_PSQT + (rank * 4 + ed) * 2;
                mg += sign * p[idx] as i32;
                eg += sign * p[idx + 1] as i32;
            }
            PieceType::Bishop => {
                let idx = IDX_BISHOP_PSQT + (rank * 4 + ed) * 2;
                mg += sign * p[idx] as i32;
                eg += sign * p[idx + 1] as i32;
            }
            PieceType::Rook => {
                let idx = IDX_ROOK_PSQT + (rank * 4 + ed) * 2;
                mg += sign * p[idx] as i32;
                eg += sign * p[idx + 1] as i32;
            }
            PieceType::Queen => {
                let idx = IDX_QUEEN_PSQT + (rank * 4 + ed) * 2;
                mg += sign * p[idx] as i32;
                eg += sign * p[idx + 1] as i32;
            }
            PieceType::King => {
                let idx = IDX_KING_PSQT + (rank * 4 + ed) * 2;
                mg += sign * p[idx] as i32;
                eg += sign * p[idx + 1] as i32;
            }
            PieceType::Pawn => {
                // rank 0 and 7 unused; ranks 1-6 map to pawn_bonus indices 0-5
                if (1..=6).contains(&rank) {
                    let rank_idx = rank - 1;
                    let idx = IDX_PAWN_PSQT + (rank_idx * 8 + file as usize) * 2;
                    mg += sign * p[idx] as i32;
                    eg += sign * p[idx + 1] as i32;
                }
            }
            _ => {}
        }
    }

    (mg, eg)
}

fn imbalance_total_fixed(pos: &Position) -> i32 {
    (imbalance_for_color_fixed(pos, Color::White) - imbalance_for_color_fixed(pos, Color::Black)) / 16
}

fn imbalance_for_color_fixed(pos: &Position, us: Color) -> i32 {
    let them = us.opposite();
    let quadratic_ours: [[i32; 6]; 6] = [
        [1438,0,0,0,0,0],[40,38,0,0,0,0],[32,255,-62,0,0,0],
        [0,104,4,0,0,0],[-26,-2,47,105,-208,0],[-189,24,117,133,-134,-6],
    ];
    let quadratic_theirs: [[i32; 6]; 6] = [
        [0,0,0,0,0,0],[36,0,0,0,0,0],[9,63,0,0,0,0],
        [59,65,42,0,0,0],[46,39,24,-24,0,0],[97,100,-42,137,268,0],
    ];
    let mut count_us = [0i32; 6];
    let mut count_them = [0i32; 6];
    count_us[0] = if pos.piece_count[us as usize][PieceType::Bishop as usize] > 1 { 1 } else { 0 };
    count_them[0] = if pos.piece_count[them as usize][PieceType::Bishop as usize] > 1 { 1 } else { 0 };
    count_us[1] = pos.piece_count[us as usize][PieceType::Pawn as usize] as i32;
    count_us[2] = pos.piece_count[us as usize][PieceType::Knight as usize] as i32;
    count_us[3] = pos.piece_count[us as usize][PieceType::Bishop as usize] as i32;
    count_us[4] = pos.piece_count[us as usize][PieceType::Rook as usize] as i32;
    count_us[5] = pos.piece_count[us as usize][PieceType::Queen as usize] as i32;
    count_them[1] = pos.piece_count[them as usize][PieceType::Pawn as usize] as i32;
    count_them[2] = pos.piece_count[them as usize][PieceType::Knight as usize] as i32;
    count_them[3] = pos.piece_count[them as usize][PieceType::Bishop as usize] as i32;
    count_them[4] = pos.piece_count[them as usize][PieceType::Rook as usize] as i32;
    count_them[5] = pos.piece_count[them as usize][PieceType::Queen as usize] as i32;

    let mut bonus = 0i32;
    for pt1 in 0..6 {
        if count_us[pt1] == 0 { continue; }
        let mut v = quadratic_ours[pt1][pt1] * count_us[pt1];
        for pt2 in 0..pt1 {
            v += quadratic_ours[pt1][pt2] * count_us[pt2]
                + quadratic_theirs[pt1][pt2] * count_them[pt2];
        }
        bonus += count_us[pt1] * v;
    }
    bonus
}

// ============================================================================
// Simplified pawn info (no hash table)
// ============================================================================

struct SimplePawnInfo {
    score_mg: i32,
    score_eg: i32,
    passed_pawns: [Bitboard; 2],
    pawn_attacks: [Bitboard; 2],
    pawn_attacks_2: [Bitboard; 2],
    pawn_span: [Bitboard; 2],
    blocked_count: i32,
    shelter_score_mg: [i32; 2],
}

fn pawn_attacks_bb_simple(color: Color, pawns: Bitboard) -> Bitboard {
    match color {
        Color::White => shift_north_east(pawns) | shift_north_west(pawns),
        Color::Black => shift_south_east(pawns) | shift_south_west(pawns),
    }
}

fn pawn_double_attacks_bb_simple(color: Color, pawns: Bitboard) -> Bitboard {
    match color {
        Color::White => shift_north_east(pawns) & shift_north_west(pawns),
        Color::Black => shift_south_east(pawns) & shift_south_west(pawns),
    }
}

fn shift_up_simple(color: Color, bb: Bitboard) -> Bitboard {
    match color {
        Color::White => shift_north(bb),
        Color::Black => shift_south(bb),
    }
}

fn shift_down_simple(color: Color, bb: Bitboard) -> Bitboard {
    match color {
        Color::White => shift_south(bb),
        Color::Black => shift_north(bb),
    }
}

fn shift_up_sq_simple(color: Color, sq: Square) -> Square {
    match color {
        Color::White => if sq.rank() < 7 { Square::new(sq as u8 + 8) } else { sq },
        Color::Black => if sq.rank() > 0 { Square::new(sq as u8 - 8) } else { sq },
    }
}

fn frontmost_rank_simple(color: Color, pawns: Bitboard) -> u8 {
    if pawns == 0 { return 0; }
    match color {
        Color::White => {
            let sq = 63 - pawns.leading_zeros() as u8;
            Square::new(sq).rank()
        }
        Color::Black => {
            let sq = pawns.trailing_zeros() as u8;
            7 - Square::new(sq).rank()
        }
    }
}

fn evaluate_pawns_params(pos: &Position, params: &EvalParams) -> SimplePawnInfo {
    let white_pawns = pos.pieces(Color::White, PieceType::Pawn);
    let black_pawns = pos.pieces(Color::Black, PieceType::Pawn);

    let mut info = SimplePawnInfo {
        score_mg: 0, score_eg: 0,
        passed_pawns: [0; 2],
        pawn_attacks: [
            pawn_attacks_bb_simple(Color::White, white_pawns),
            pawn_attacks_bb_simple(Color::Black, black_pawns),
        ],
        pawn_attacks_2: [
            pawn_double_attacks_bb_simple(Color::White, white_pawns),
            pawn_double_attacks_bb_simple(Color::Black, black_pawns),
        ],
        pawn_span: [0; 2],
        blocked_count: 0,
        shelter_score_mg: [0; 2],
    };

    let (wmg, weg) = evaluate_pawns_for_color_params(pos, Color::White, &mut info, params);
    info.score_mg += wmg;
    info.score_eg += weg;
    let (bmg, beg) = evaluate_pawns_for_color_params(pos, Color::Black, &mut info, params);
    info.score_mg -= bmg;
    info.score_eg -= beg;

    let white_blocked = shift_north(white_pawns) & (black_pawns | info.pawn_attacks_2[1]);
    let black_blocked = shift_south(black_pawns) & (white_pawns | info.pawn_attacks_2[0]);
    info.blocked_count = popcount(white_blocked) as i32 + popcount(black_blocked) as i32;

    // Shelter
    info.shelter_score_mg[0] = evaluate_shelter_params(pos, Color::White, params);
    info.shelter_score_mg[1] = evaluate_shelter_params(pos, Color::Black, params);

    info
}

fn evaluate_pawns_for_color_params(
    pos: &Position, us: Color, info: &mut SimplePawnInfo, params: &EvalParams,
) -> (i32, i32) {
    let p = &params.params;
    let them = us.opposite();
    let our_pawns = pos.pieces(us, PieceType::Pawn);
    let their_pawns = pos.pieces(them, PieceType::Pawn);
    let mut mg = 0i32;
    let mut eg = 0i32;

    let mut pawns = our_pawns;
    while pawns != 0 {
        let sq = pop_lsb(&mut pawns);
        let r = sq.relative_rank(us);
        let adj = adjacent_files_bb(sq);
        let opposed = forward_file_bb(us, sq) & their_pawns != 0;
        let phalanx = our_pawns & rank_bb(sq) & adj;
        let support = our_pawns & pawn_attacks(them, sq);
        let connected = phalanx != 0 || support != 0;
        let neighbours = our_pawns & adj;

        let stoppers = their_pawns & passed_pawn_span(us, sq);
        let lever = their_pawns & pawn_attacks(us, sq);
        let lever_push = their_pawns & pawn_attacks(us, shift_up_sq_simple(us, sq));
        let blocked = their_pawns & square_bb(shift_up_sq_simple(us, sq));
        let friendly_ahead = our_pawns & forward_file_bb(us, sq);

        if friendly_ahead == 0 {
            let is_passed = (stoppers == lever)
                || (stoppers == lever_push && popcount(phalanx) >= popcount(lever_push))
                || (stoppers == blocked && r >= 4 && {
                    let sp = shift_up_simple(us, support) & !pos.occupied();
                    sp != 0
                });
            if is_passed {
                info.passed_pawns[us as usize] |= square_bb(sq);
            }
        }

        info.pawn_span[us as usize] |= pawn_attack_span(us, sq);

        if connected {
            let v_base = p[IDX_CONNECTED + r as usize] as i32;
            let is_phalanx = if phalanx != 0 { 1 } else { 0 };
            let is_opposed = if opposed { 1 } else { 0 };
            let v = v_base * (2 + is_phalanx - is_opposed) + 21 * popcount(support) as i32;
            let r_factor = if r >= 2 { r as i32 - 2 } else { 0 };
            mg += v;
            eg += v * r_factor / 4;
        } else if neighbours == 0 {
            mg -= p[IDX_ISOLATED] as i32;
            eg -= p[IDX_ISOLATED + 1] as i32;
            if !opposed {
                mg -= p[IDX_WEAK_UNOPPOSED] as i32;
                eg -= p[IDX_WEAK_UNOPPOSED + 1] as i32;
            }
        } else {
            let advance_sq = shift_up_sq_simple(us, sq);
            let behind_support = our_pawns & pawn_attack_span(them, advance_sq);
            if behind_support == 0 {
                let advance_attacked = pawn_attacks_bb_simple(them, their_pawns) & square_bb(advance_sq);
                let advance_blocked = blocked != 0;
                if advance_attacked != 0 || advance_blocked {
                    mg -= p[IDX_BACKWARD] as i32;
                    eg -= p[IDX_BACKWARD + 1] as i32;
                    if !opposed {
                        mg -= p[IDX_WEAK_UNOPPOSED] as i32;
                        eg -= p[IDX_WEAK_UNOPPOSED + 1] as i32;
                    }
                }
            }
        }

        if !connected {
            let behind = our_pawns & forward_file_bb(them, sq);
            if behind != 0 {
                mg -= p[IDX_DOUBLED] as i32;
                eg -= p[IDX_DOUBLED + 1] as i32;
            }
        }

        if !connected && popcount(lever) >= 2 {
            mg -= p[IDX_WEAK_LEVER] as i32;
            eg -= p[IDX_WEAK_LEVER + 1] as i32;
        }

        if r == 4 && blocked != 0 {
            mg += p[IDX_BLOCKED_PAWN] as i32;
            eg += p[IDX_BLOCKED_PAWN + 1] as i32;
        } else if r == 5 && blocked != 0 {
            mg += p[IDX_BLOCKED_PAWN + 2] as i32;
            eg += p[IDX_BLOCKED_PAWN + 3] as i32;
        }
    }

    (mg, eg)
}

fn evaluate_shelter_params(pos: &Position, us: Color, params: &EvalParams) -> i32 {
    let ksq = pos.king_square(us);
    let mut best = evaluate_shelter_at_params(pos, us, ksq, params);

    let (ks_sq, ks_cr) = match us {
        Color::White => (Square::G1, CastlingRights::WHITE_OO),
        Color::Black => (Square::G8, CastlingRights::BLACK_OO),
    };
    if pos.state().castling_rights.has(ks_cr) {
        let s = evaluate_shelter_at_params(pos, us, ks_sq, params);
        if s > best { best = s; }
    }

    let (qs_sq, qs_cr) = match us {
        Color::White => (Square::C1, CastlingRights::WHITE_OOO),
        Color::Black => (Square::C8, CastlingRights::BLACK_OOO),
    };
    if pos.state().castling_rights.has(qs_cr) {
        let s = evaluate_shelter_at_params(pos, us, qs_sq, params);
        if s > best { best = s; }
    }

    best
}

fn evaluate_shelter_at_params(pos: &Position, us: Color, ksq: Square, params: &EvalParams) -> i32 {
    let p = &params.params;
    let them = us.opposite();
    let our_pawns = pos.pieces(us, PieceType::Pawn);
    let their_pawns = pos.pieces(them, PieceType::Pawn);
    let mut bonus = 5i32;
    let kf = ksq.file().clamp(1, 6);

    for f in (kf - 1)..=(kf + 1) {
        let file_mask = FILE_A_BB << f;
        let d = edge_distance(f) as usize;

        let our_on_file = our_pawns & file_mask;
        let our_rank = frontmost_rank_simple(us, our_on_file);

        let their_on_file = their_pawns & file_mask;
        let their_rank_raw = frontmost_rank_simple(them, their_on_file);
        let their_rank = if their_rank_raw == 0 { 0 } else { 7 - their_rank_raw };

        let shelter_idx = our_rank.min(6) as usize;
        bonus += p[IDX_SHELTER_STRENGTH + d * 7 + shelter_idx] as i32;

        let their_idx = their_rank.min(6) as usize;
        if our_rank > 0 && our_rank as i32 == their_rank as i32 - 1 {
            // Blocked storm - use fixed values (these are Score, mg-only contribution)
            let blocked_storm_mg: [i32; 7] = [0, 0, 76, -10, -7, -4, -1];
            bonus -= blocked_storm_mg[their_idx];
        } else {
            bonus -= p[IDX_UNBLOCKED_STORM + d * 7 + their_idx] as i32;
        }
    }

    bonus
}

// ============================================================================
// Simplified eval info
// ============================================================================

struct SimpleEvalInfo {
    attacked_by: [[Bitboard; 8]; 2],
    attacked_by2: [Bitboard; 2],
    king_ring: [Bitboard; 2],
    mobility_area: [Bitboard; 2],
    king_attackers_count: [i32; 2],
    king_attackers_weight: [i32; 2],
    king_attacks_count: [i32; 2],
    mobility_mg: [i32; 2],
    mobility_eg: [i32; 2],
}

fn init_eval_info_simple(pos: &Position, pawn_info: &SimplePawnInfo) -> SimpleEvalInfo {
    let mut ei = SimpleEvalInfo {
        attacked_by: [[0; 8]; 2],
        attacked_by2: [0; 2],
        king_ring: [0; 2],
        mobility_area: [0; 2],
        king_attackers_count: [0; 2],
        king_attackers_weight: [0; 2],
        king_attacks_count: [0; 2],
        mobility_mg: [0; 2],
        mobility_eg: [0; 2],
    };

    for &us in &[Color::White, Color::Black] {
        let them = us.opposite();
        let ui = us as usize;
        let ti = them as usize;

        let ksq = pos.king_square(us);
        let king_atk = king_attacks(ksq);
        ei.attacked_by[ui][PieceType::King as usize] = king_atk;
        ei.attacked_by[ui][PieceType::Pawn as usize] = pawn_info.pawn_attacks[ui];
        ei.attacked_by2[ui] = pawn_info.pawn_attacks_2[ui] | (king_atk & pawn_info.pawn_attacks[ui]);
        ei.attacked_by[ui][PieceType::AllPieces as usize] = king_atk | pawn_info.pawn_attacks[ui];

        let our_pawns = pos.pieces(us, PieceType::Pawn);
        let low_ranks = match us {
            Color::White => RANK_1_BB | RANK_2_BB,
            Color::Black => RANK_7_BB | RANK_8_BB,
        };
        let blocked_or_low = our_pawns & (low_ranks | shift_down_simple(us, pos.occupied()));
        let our_king_queen = pos.pieces(us, PieceType::King) | pos.pieces(us, PieceType::Queen);
        let blockers_for_our_king = pos.state().blockers_for_king[ui];
        ei.mobility_area[ui] = !(blocked_or_low | our_king_queen | blockers_for_our_king | pawn_info.pawn_attacks[ti]);

        let cf = ksq.file().clamp(1, 6);
        let cr = ksq.rank().clamp(1, 6);
        let clamped_sq = Square::make(cf, cr);
        ei.king_ring[ui] = king_attacks(clamped_sq) | square_bb(clamped_sq);
        ei.king_ring[ui] &= !pawn_info.pawn_attacks_2[ui];

        ei.king_attackers_count[ui] = popcount(ei.king_ring[ti] & pawn_info.pawn_attacks[ui]) as i32;
    }

    ei
}

fn evaluate_pieces_params(
    pos: &Position, ei: &mut SimpleEvalInfo, pawn_info: &SimplePawnInfo, params: &EvalParams,
) -> (i32, i32) {
    let p = &params.params;
    let mut total_mg = 0i32;
    let mut total_eg = 0i32;

    for &us in &[Color::White, Color::Black] {
        let them = us.opposite();
        let ui = us as usize;
        let ti = them as usize;
        let occupied = pos.occupied();
        let our_king_sq = pos.king_square(us);
        let sign = if us == Color::White { 1 } else { -1 };

        for &pt in &[PieceType::Knight, PieceType::Bishop, PieceType::Rook, PieceType::Queen] {
            let mut pieces = pos.pieces(us, pt);
            while pieces != 0 {
                let sq = pop_lsb(&mut pieces);

                let attacks = match pt {
                    PieceType::Knight => knight_attacks(sq),
                    PieceType::Bishop => {
                        let occ = occupied ^ pos.pieces_by_type(PieceType::Queen);
                        bishop_attacks(sq, occ)
                    }
                    PieceType::Rook => {
                        let occ = occupied ^ pos.pieces_by_type(PieceType::Queen) ^ pos.pieces(us, PieceType::Rook);
                        rook_attacks(sq, occ)
                    }
                    PieceType::Queen => queen_attacks(sq, occupied),
                    _ => 0,
                };

                let mut effective_attacks = attacks;
                if pos.state().blockers_for_king[ui] & square_bb(sq) != 0 {
                    unsafe {
                        effective_attacks &= LINE_BB[our_king_sq as u8 as usize][sq as u8 as usize];
                    }
                }

                ei.attacked_by2[ui] |= ei.attacked_by[ui][PieceType::AllPieces as usize] & effective_attacks;
                ei.attacked_by[ui][pt as usize] |= effective_attacks;
                ei.attacked_by[ui][PieceType::AllPieces as usize] |= effective_attacks;

                if effective_attacks & ei.king_ring[ti] != 0 {
                    ei.king_attackers_count[ui] += 1;
                    let kaw_idx = match pt {
                        PieceType::Knight => 0,
                        PieceType::Bishop => 1,
                        PieceType::Rook => 2,
                        PieceType::Queen => 3,
                        _ => 0,
                    };
                    ei.king_attackers_weight[ui] += p[IDX_KING_ATTACK_WEIGHTS + kaw_idx] as i32;
                    ei.king_attacks_count[ui] += popcount(effective_attacks & ei.attacked_by[ti][PieceType::King as usize]) as i32;
                }

                // Mobility
                let mob = popcount(effective_attacks & ei.mobility_area[ui]) as usize;
                let (mob_mg, mob_eg) = match pt {
                    PieceType::Knight => {
                        let m = mob.min(8);
                        (p[IDX_MOBILITY_KNIGHT + m * 2] as i32, p[IDX_MOBILITY_KNIGHT + m * 2 + 1] as i32)
                    }
                    PieceType::Bishop => {
                        let m = mob.min(13);
                        (p[IDX_MOBILITY_BISHOP + m * 2] as i32, p[IDX_MOBILITY_BISHOP + m * 2 + 1] as i32)
                    }
                    PieceType::Rook => {
                        let m = mob.min(14);
                        (p[IDX_MOBILITY_ROOK + m * 2] as i32, p[IDX_MOBILITY_ROOK + m * 2 + 1] as i32)
                    }
                    PieceType::Queen => {
                        let m = mob.min(27);
                        (p[IDX_MOBILITY_QUEEN + m * 2] as i32, p[IDX_MOBILITY_QUEEN + m * 2 + 1] as i32)
                    }
                    _ => (0, 0),
                };
                ei.mobility_mg[ui] += mob_mg;
                ei.mobility_eg[ui] += mob_eg;

                // Piece-specific evaluation
                let rel_rank = sq.relative_rank(us);
                let mut pmg = 0i32;
                let mut peg = 0i32;

                match pt {
                    PieceType::Knight | PieceType::Bishop => {
                        let pt_idx = if pt == PieceType::Knight { 0 } else { 1 };

                        // Outpost
                        let outpost_ranks = match us {
                            Color::White => RANK_4_BB | RANK_5_BB | RANK_6_BB,
                            Color::Black => RANK_3_BB | RANK_4_BB | RANK_5_BB,
                        };
                        if square_bb(sq) & outpost_ranks != 0
                            && pawn_info.pawn_attacks[ui] & square_bb(sq) != 0
                            && pawn_info.pawn_span[ti] & square_bb(sq) == 0
                        {
                            pmg += p[IDX_OUTPOST + pt_idx * 2] as i32;
                            peg += p[IDX_OUTPOST + pt_idx * 2 + 1] as i32;

                            if pt == PieceType::Knight {
                                let on_center = square_bb(sq) & CENTER_FILES != 0;
                                if !on_center {
                                    let enemy_np = pos.pieces_by_color(them) & !pos.pieces_by_type(PieceType::Pawn);
                                    let attacks_enemy = effective_attacks & enemy_np;
                                    let king_flank_bb = king_flank_for_file_fn(sq.file());
                                    let enemy_on_flank = enemy_np & king_flank_bb;
                                    if attacks_enemy == 0 && popcount(enemy_on_flank) <= 1 {
                                        pmg += p[IDX_BAD_OUTPOST] as i32;
                                        peg += p[IDX_BAD_OUTPOST + 1] as i32;
                                    }
                                }
                            }
                        } else if pt == PieceType::Knight {
                            let outpost_squares = outpost_ranks & !pawn_info.pawn_span[ti] & pawn_info.pawn_attacks[ui];
                            if effective_attacks & outpost_squares != 0 {
                                pmg += p[IDX_REACHABLE_OUTPOST] as i32;
                                peg += p[IDX_REACHABLE_OUTPOST + 1] as i32;
                            }
                        }

                        // King protector
                        let king_dist = square_distance(sq, our_king_sq) as i32;
                        pmg -= p[IDX_KING_PROTECTOR + pt_idx * 2] as i32 * king_dist;
                        peg -= p[IDX_KING_PROTECTOR + pt_idx * 2 + 1] as i32 * king_dist;

                        // Minor behind pawn
                        let sq_ahead = shift_up_sq_simple(us, sq);
                        if pos.pieces_by_type(PieceType::Pawn) & square_bb(sq_ahead) != 0 {
                            pmg += p[IDX_MINOR_BEHIND_PAWN] as i32;
                            peg += p[IDX_MINOR_BEHIND_PAWN + 1] as i32;
                        }

                        // Bishop-specific
                        if pt == PieceType::Bishop {
                            let is_light_sq = (sq.file() + sq.rank()) % 2 != 0;
                            let same_color_mask = if is_light_sq { 0x55AA55AA55AA55AA_u64 } else { 0xAA55AA55AA55AA55_u64 };
                            let same_color_pawns = pos.pieces(us, PieceType::Pawn) & same_color_mask;
                            let count_same = popcount(same_color_pawns) as i32;
                            let own_pawn_protects = pawn_info.pawn_attacks[ui] & square_bb(sq) != 0;
                            let blocked_center = pos.pieces(us, PieceType::Pawn)
                                & shift_down_simple(us, pos.occupied())
                                & CENTER_FILES;
                            let mult = (1 - own_pawn_protects as i32) + popcount(blocked_center) as i32;
                            pmg -= p[IDX_BISHOP_PAWNS] as i32 * count_same * mult;
                            peg -= p[IDX_BISHOP_PAWNS + 1] as i32 * count_same * mult;

                            let xray = pos.pieces(them, PieceType::Pawn) & bishop_attacks(sq, 0);
                            pmg -= p[IDX_BISHOP_XRAY_PAWNS] as i32 * popcount(xray) as i32;
                            peg -= p[IDX_BISHOP_XRAY_PAWNS + 1] as i32 * popcount(xray) as i32;

                            let center = (FILE_D_BB | FILE_E_BB) & (RANK_4_BB | RANK_5_BB);
                            let center_sight = bishop_attacks(sq, pos.pieces_by_type(PieceType::Pawn)) & center;
                            if popcount(center_sight) >= 2 {
                                pmg += p[IDX_LONG_DIAGONAL_BISHOP] as i32;
                                peg += p[IDX_LONG_DIAGONAL_BISHOP + 1] as i32;
                            }

                            if effective_attacks & ei.king_ring[ti] != 0 {
                                pmg += p[IDX_BISHOP_ON_KING_RING] as i32;
                                peg += p[IDX_BISHOP_ON_KING_RING + 1] as i32;
                            }
                        }
                    }
                    PieceType::Rook => {
                        let our_pawns_on_file = pos.pieces(us, PieceType::Pawn) & file_bb(sq);
                        let their_pawns_on_file = pos.pieces(them, PieceType::Pawn) & file_bb(sq);
                        if our_pawns_on_file == 0 {
                            if their_pawns_on_file == 0 {
                                pmg += p[IDX_ROOK_ON_FILE + 2] as i32;
                                peg += p[IDX_ROOK_ON_FILE + 3] as i32;
                            } else {
                                pmg += p[IDX_ROOK_ON_FILE] as i32;
                                peg += p[IDX_ROOK_ON_FILE + 1] as i32;
                            }
                        }

                        if file_bb(sq) & pos.pieces_by_type(PieceType::Queen) != 0 {
                            pmg += p[IDX_ROOK_ON_QUEEN_FILE] as i32;
                            peg += p[IDX_ROOK_ON_QUEEN_FILE + 1] as i32;
                        }

                        if file_bb(sq) & ei.king_ring[ti] != 0 {
                            pmg += p[IDX_ROOK_ON_KING_RING] as i32;
                            peg += p[IDX_ROOK_ON_KING_RING + 1] as i32;
                        }

                        if mob <= 3 {
                            let king_file = our_king_sq.file();
                            let rook_file = sq.file();
                            if (king_file < 4) == (rook_file < 4) {
                                let has_castling = match us {
                                    Color::White => pos.state().castling_rights.has(CastlingRights::WHITE_BOTH),
                                    Color::Black => pos.state().castling_rights.has(CastlingRights::BLACK_BOTH),
                                };
                                let mult = 1 + (!has_castling) as i32;
                                pmg -= p[IDX_TRAPPED_ROOK] as i32 * mult;
                                peg -= p[IDX_TRAPPED_ROOK + 1] as i32 * mult;
                            }
                        }
                    }
                    PieceType::Queen => {
                        let enemy_sliders = pos.pieces(them, PieceType::Rook) | pos.pieces(them, PieceType::Bishop);
                        if enemy_sliders != 0 {
                            let mut sliders = enemy_sliders;
                            while sliders != 0 {
                                let slider_sq = pop_lsb(&mut sliders);
                                unsafe {
                                    if LINE_BB[sq as u8 as usize][slider_sq as u8 as usize] != 0 {
                                        let between = BETWEEN_BB[sq as u8 as usize][slider_sq as u8 as usize];
                                        let blockers = between & occupied;
                                        if popcount(blockers) == 1 {
                                            pmg -= p[IDX_WEAK_QUEEN] as i32;
                                            peg -= p[IDX_WEAK_QUEEN + 1] as i32;
                                            break;
                                        }
                                    }
                                }
                            }
                        }
                        if rel_rank > 4 && pawn_info.pawn_span[ti] & square_bb(sq) == 0 {
                            pmg += p[IDX_QUEEN_INFILTRATION] as i32;
                            peg += p[IDX_QUEEN_INFILTRATION + 1] as i32;
                        }
                    }
                    _ => {}
                }

                total_mg += sign * pmg;
                total_eg += sign * peg;
            }
        }
    }

    (total_mg, total_eg)
}

fn king_flank_for_file_fn(f: u8) -> Bitboard {
    match f {
        0 => QUEEN_SIDE & !FILE_D_BB,
        1 => QUEEN_SIDE,
        2 => QUEEN_SIDE,
        3 => CENTER_FILES,
        4 => CENTER_FILES,
        5 => KING_SIDE,
        6 => KING_SIDE,
        7 => KING_SIDE & !FILE_E_BB,
        _ => 0,
    }
}

fn evaluate_king_params(
    pos: &Position, ei: &SimpleEvalInfo, pawn_info: &SimplePawnInfo, us: Color, params: &EvalParams,
) -> (i32, i32) {
    let p = &params.params;
    let them = us.opposite();
    let ui = us as usize;
    let ti = them as usize;
    let ksq = pos.king_square(us);
    let mut mg = 0i32;
    let mut eg = 0i32;

    // Shelter (mg only)
    mg += pawn_info.shelter_score_mg[ui];
    eg += 5; // fixed eg from shelter base

    // King danger
    let weak = ei.attacked_by[ti][PieceType::AllPieces as usize]
        & !ei.attacked_by2[ui]
        & (!ei.attacked_by[ui][PieceType::AllPieces as usize]
           | ei.attacked_by[ui][PieceType::King as usize]
           | ei.attacked_by[ui][PieceType::Queen as usize]);

    let safe = !pos.pieces_by_color(them)
        & (!ei.attacked_by[ui][PieceType::AllPieces as usize]
           | (weak & ei.attacked_by2[ti]));

    let occupied = pos.occupied();
    let knight_checks = knight_attacks(ksq) & ei.attacked_by[ti][PieceType::Knight as usize];
    let safe_knight_checks = knight_checks & safe;
    let bishop_checks = bishop_attacks(ksq, occupied) & ei.attacked_by[ti][PieceType::Bishop as usize];
    let rook_checks = rook_attacks(ksq, occupied) & ei.attacked_by[ti][PieceType::Rook as usize];
    let queen_checks_bishop = bishop_attacks(ksq, occupied) & ei.attacked_by[ti][PieceType::Queen as usize];
    let queen_checks_rook = rook_attacks(ksq, occupied) & ei.attacked_by[ti][PieceType::Queen as usize];

    let safe_rook_checks = rook_checks & safe;
    let safe_queen_rook = queen_checks_rook & safe & !safe_rook_checks;
    let safe_bishop_checks = bishop_checks & safe & !queen_checks_bishop;
    let safe_queen_bishop = queen_checks_bishop & safe & !bishop_checks;
    let safe_queen_checks = safe_queen_rook | safe_queen_bishop;
    let unsafe_checks = (knight_checks | bishop_checks | rook_checks) & !safe;

    let mut king_danger = 0i32;

    if safe_knight_checks != 0 {
        let idx = if more_than_one(safe_knight_checks) { 1 } else { 0 };
        king_danger += p[IDX_SAFE_CHECK + idx] as i32;
    }
    if safe_bishop_checks != 0 {
        let idx = if more_than_one(safe_bishop_checks) { 1 } else { 0 };
        king_danger += p[IDX_SAFE_CHECK + 2 + idx] as i32;
    }
    if safe_rook_checks != 0 {
        let idx = if more_than_one(safe_rook_checks) { 1 } else { 0 };
        king_danger += p[IDX_SAFE_CHECK + 4 + idx] as i32;
    }
    if safe_queen_checks != 0 {
        let idx = if more_than_one(safe_queen_checks) { 1 } else { 0 };
        king_danger += p[IDX_SAFE_CHECK + 6 + idx] as i32;
    }

    let king_flank = king_flank_for_file_fn(ksq.file());
    let camp = match us {
        Color::White => RANK_1_BB | RANK_2_BB | RANK_3_BB | RANK_4_BB | RANK_5_BB,
        Color::Black => RANK_4_BB | RANK_5_BB | RANK_6_BB | RANK_7_BB | RANK_8_BB,
    };
    let b1 = ei.attacked_by[ti][PieceType::AllPieces as usize] & king_flank & camp;
    let b2 = b1 & ei.attacked_by2[ti];
    let b3 = ei.attacked_by[ui][PieceType::AllPieces as usize] & king_flank & camp;
    let king_flank_attack = popcount(b1) as i32 + popcount(b2) as i32;
    let king_flank_defense = popcount(b3) as i32;

    let enemy_no_queen = pos.piece_count[them as usize][PieceType::Queen as usize] == 0;
    let king_atk = ei.attacked_by[ui][PieceType::King as usize];
    let knight_defends = ei.attacked_by[ui][PieceType::Knight as usize] & king_atk;

    king_danger += ei.king_attackers_count[ti] * ei.king_attackers_weight[ti];
    king_danger += p[IDX_KING_DANGER_WEAK_RING] as i32 * popcount(ei.king_ring[ui] & weak) as i32;
    king_danger += p[IDX_KING_DANGER_UNSAFE_CHECK] as i32 * popcount(unsafe_checks) as i32;
    king_danger += p[IDX_KING_DANGER_BLOCKERS] as i32 * popcount(pos.state().blockers_for_king[ui]) as i32;
    king_danger += p[IDX_KING_DANGER_ATTACKS_COUNT] as i32 * ei.king_attacks_count[ti];
    king_danger += 3 * king_flank_attack * king_flank_attack / 8;

    let mob_diff_mg = ei.mobility_mg[ti] - ei.mobility_mg[ui];
    king_danger += mob_diff_mg;

    if enemy_no_queen {
        king_danger += p[IDX_KING_DANGER_NO_QUEEN] as i32;
    }
    if knight_defends != 0 {
        king_danger += p[IDX_KING_DANGER_KNIGHT_DEF] as i32;
    }
    king_danger -= 6 * pawn_info.shelter_score_mg[ui] / 8;
    king_danger -= 4 * king_flank_defense;
    king_danger += p[IDX_KING_DANGER_BASE] as i32;

    if king_danger > 100 {
        mg -= king_danger * king_danger / 4096;
        eg -= king_danger / 16;
    }

    // Pawnless flank
    if pos.pieces_by_type(PieceType::Pawn) & king_flank == 0 {
        mg -= p[IDX_PAWNLESS_FLANK] as i32;
        eg -= p[IDX_PAWNLESS_FLANK + 1] as i32;
    }

    mg -= p[IDX_FLANK_ATTACKS] as i32 * king_flank_attack;
    eg -= p[IDX_FLANK_ATTACKS + 1] as i32 * king_flank_attack;

    (mg, eg)
}

fn evaluate_passed_params(
    pos: &Position, ei: &SimpleEvalInfo, pawn_info: &SimplePawnInfo, us: Color, params: &EvalParams,
) -> (i32, i32) {
    let p = &params.params;
    let them = us.opposite();
    let ti = them as usize;
    let ui = us as usize;
    let mut mg = 0i32;
    let mut eg = 0i32;

    let our_king_sq = pos.king_square(us);
    let their_king_sq = pos.king_square(them);

    let helpers = shift_up_simple(us, pos.pieces(us, PieceType::Pawn))
        & !pos.pieces_by_color(them)
        & (!ei.attacked_by2[ti] | ei.attacked_by[ui][PieceType::AllPieces as usize]);
    let blocked_passed = pawn_info.passed_pawns[ui] & shift_down_simple(us, pos.pieces(them, PieceType::Pawn));
    let unhelped = blocked_passed & !shift_down_simple(us, helpers);
    let mut passed = pawn_info.passed_pawns[ui] & !unhelped;

    while passed != 0 {
        let sq = pop_lsb(&mut passed);
        let r = sq.relative_rank(us) as usize;

        let r_mg = p[IDX_PASSED_RANK + r * 2] as i32;
        let r_eg = p[IDX_PASSED_RANK + r * 2 + 1] as i32;
        let ed = edge_distance(sq.file()) as i32;
        let f_mg = p[IDX_PASSED_FILE] as i32;
        let f_eg = p[IDX_PASSED_FILE + 1] as i32;

        let mut bonus_mg = r_mg - f_mg * ed;
        let mut bonus_eg = r_eg - f_eg * ed;

        if r > 3 {
            let w = 5 * r as i32 - 13;
            let block_sq = shift_up_sq_simple(us, sq);
            let enemy_kp = (square_distance(their_king_sq, block_sq) as i32).min(5);
            let our_kp = (square_distance(our_king_sq, block_sq) as i32).min(5);
            let eg_adj = (enemy_kp * 19 / 4 - our_kp * 2) * w;

            if r != 6 {
                let next_sq = shift_up_sq_simple(us, block_sq);
                let next_dist = (square_distance(our_king_sq, next_sq) as i32).min(5);
                bonus_eg += eg_adj - next_dist * w;
            } else {
                bonus_eg += eg_adj;
            }

            if pos.piece_on(block_sq) == Piece::NoPiece {
                let squares_to_queen = forward_file_bb(us, sq);
                let pspan = passed_pawn_span(us, sq);
                let enemy_behind = pos.pieces(them, PieceType::Rook) | pos.pieces(them, PieceType::Queen);
                let behind_on_file = enemy_behind & file_bb(sq) & forward_file_bb(them, sq);

                let mut unsafe_squares = pspan;
                if behind_on_file == 0 {
                    unsafe_squares &= ei.attacked_by[ti][PieceType::AllPieces as usize];
                }

                let k = if unsafe_squares == 0 { 35 }
                    else if unsafe_squares & squares_to_queen == 0 { 20 }
                    else if unsafe_squares & square_bb(block_sq) == 0 { 9 }
                    else { 0 };

                let friendly_behind = (pos.pieces(us, PieceType::Rook) | pos.pieces(us, PieceType::Queen))
                    & file_bb(sq) & forward_file_bb(them, sq);
                let block_attacked = ei.attacked_by[ui][PieceType::AllPieces as usize] & square_bb(block_sq);
                let k = k + if friendly_behind != 0 || block_attacked != 0 { 5 } else { 0 };

                let kw = k * w;
                bonus_mg += kw;
                bonus_eg += kw;
            }
        }

        mg += bonus_mg;
        eg += bonus_eg;
    }

    (mg, eg)
}

fn evaluate_threats_params(
    pos: &Position, ei: &SimpleEvalInfo, pawn_info: &SimplePawnInfo, us: Color, params: &EvalParams,
) -> (i32, i32) {
    let p = &params.params;
    let them = us.opposite();
    let ui = us as usize;
    let ti = them as usize;
    let mut mg = 0i32;
    let mut eg = 0i32;

    let strongly_protected = pawn_info.pawn_attacks[ti] | (ei.attacked_by2[ti] & !ei.attacked_by2[ui]);
    let enemy_non_pawns = pos.pieces_by_color(them) & !pos.pieces_by_type(PieceType::Pawn);
    let defended = enemy_non_pawns & strongly_protected;
    let weak = pos.pieces_by_color(them) & !strongly_protected & ei.attacked_by[ui][PieceType::AllPieces as usize];

    let minor_attacks = ei.attacked_by[ui][PieceType::Knight as usize] | ei.attacked_by[ui][PieceType::Bishop as usize];
    let threatened_by_minor = (defended | weak) & minor_attacks;
    if threatened_by_minor != 0 {
        let mut bb = threatened_by_minor;
        while bb != 0 {
            let sq = pop_lsb(&mut bb);
            let pt = pos.piece_on(sq).piece_type() as usize;
            mg += p[IDX_THREAT_BY_MINOR + pt * 2] as i32;
            eg += p[IDX_THREAT_BY_MINOR + pt * 2 + 1] as i32;
        }
    }

    let rook_attacks_bb = ei.attacked_by[ui][PieceType::Rook as usize];
    let threatened_by_rook = weak & rook_attacks_bb;
    if threatened_by_rook != 0 {
        let mut bb = threatened_by_rook;
        while bb != 0 {
            let sq = pop_lsb(&mut bb);
            let pt = pos.piece_on(sq).piece_type() as usize;
            mg += p[IDX_THREAT_BY_ROOK + pt * 2] as i32;
            eg += p[IDX_THREAT_BY_ROOK + pt * 2 + 1] as i32;
        }
    }

    let ksq = pos.king_square(us);
    let king_atk = king_attacks(ksq);
    let king_threats = weak & king_atk;
    if king_threats != 0 {
        mg += p[IDX_THREAT_BY_KING] as i32;
        eg += p[IDX_THREAT_BY_KING + 1] as i32;
    }

    let hanging = weak & !ei.attacked_by[ti][PieceType::AllPieces as usize];
    let hang_cnt = popcount(hanging) as i32;
    mg += p[IDX_HANGING] as i32 * hang_cnt;
    eg += p[IDX_HANGING + 1] as i32 * hang_cnt;

    let weak_qp = weak & ei.attacked_by[ti][PieceType::Queen as usize] & !ei.attacked_by2[ti];
    let wqp_cnt = popcount(weak_qp) as i32;
    mg += p[IDX_WEAK_QUEEN_PROTECTION] as i32 * wqp_cnt;
    eg += p[IDX_WEAK_QUEEN_PROTECTION + 1] as i32 * wqp_cnt;

    let restricted = ei.attacked_by[ui][PieceType::AllPieces as usize] & pos.pieces_by_color(them) & !strongly_protected;
    let rest_cnt = popcount(restricted) as i32;
    mg += p[IDX_RESTRICTED_PIECE] as i32 * rest_cnt;
    eg += p[IDX_RESTRICTED_PIECE + 1] as i32 * rest_cnt;

    let our_pawns = pos.pieces(us, PieceType::Pawn);
    let safe_pawns = our_pawns & (!ei.attacked_by[ti][PieceType::AllPieces as usize] | ei.attacked_by[ui][PieceType::AllPieces as usize]);
    let pawn_threats = pawn_attacks_bb_simple(us, safe_pawns) & enemy_non_pawns;
    let pt_cnt = popcount(pawn_threats) as i32;
    mg += p[IDX_THREAT_BY_SAFE_PAWN] as i32 * pt_cnt;
    eg += p[IDX_THREAT_BY_SAFE_PAWN + 1] as i32 * pt_cnt;

    let mut pushes = shift_up_simple(us, our_pawns) & !pos.occupied();
    let rank3 = match us { Color::White => RANK_3_BB, Color::Black => RANK_6_BB };
    pushes |= shift_up_simple(us, pushes & rank3) & !pos.occupied();
    pushes &= !pawn_info.pawn_attacks[ti]
        & (!ei.attacked_by[ti][PieceType::AllPieces as usize] | ei.attacked_by[ui][PieceType::AllPieces as usize]);
    let push_attacks = pawn_attacks_bb_simple(us, pushes) & enemy_non_pawns;
    let pa_cnt = popcount(push_attacks) as i32;
    mg += p[IDX_THREAT_BY_PAWN_PUSH] as i32 * pa_cnt;
    eg += p[IDX_THREAT_BY_PAWN_PUSH + 1] as i32 * pa_cnt;

    // Knight on queen / Slider on queen
    let enemy_queens = pos.pieces(them, PieceType::Queen);
    if enemy_queens != 0 && pos.piece_count[them as usize][PieceType::Queen as usize] == 1 {
        let queen_sq = Square::new(enemy_queens.trailing_zeros() as u8);
        let total_queens = pos.piece_count[0][PieceType::Queen as usize] + pos.piece_count[1][PieceType::Queen as usize];
        let qi = if total_queens == 1 { 1i32 } else { 0i32 };

        let safe_sq = !pos.pieces_by_color(us) & !ei.attacked_by[ti][PieceType::AllPieces as usize];
        let knight_queen = knight_attacks(queen_sq) & ei.attacked_by[ui][PieceType::Knight as usize] & safe_sq;
        let nc = popcount(knight_queen) as i32;
        mg += p[IDX_KNIGHT_ON_QUEEN] as i32 * nc * (1 + qi);
        eg += p[IDX_KNIGHT_ON_QUEEN + 1] as i32 * nc * (1 + qi);

        let slider_queen = (bishop_attacks(queen_sq, pos.occupied()) | rook_attacks(queen_sq, pos.occupied()))
            & (ei.attacked_by[ui][PieceType::Bishop as usize] | ei.attacked_by[ui][PieceType::Rook as usize])
            & safe_sq & ei.attacked_by2[ui];
        let sc = popcount(slider_queen) as i32;
        mg += p[IDX_SLIDER_ON_QUEEN] as i32 * sc * (1 + qi);
        eg += p[IDX_SLIDER_ON_QUEEN + 1] as i32 * sc * (1 + qi);
    }

    (mg, eg)
}

fn winnable_simple(
    pos: &Position, pawn_info: &SimplePawnInfo, mut mg: i32, mut eg: i32, phase: i32,
) -> i32 {
    let wksq = pos.king_square(Color::White);
    let bksq = pos.king_square(Color::Black);
    let outflanking = file_distance(wksq, bksq) as i32 - rank_distance(wksq, bksq) as i32;
    let all_pawns = pos.pieces_by_type(PieceType::Pawn);
    let pawns_on_both = (all_pawns & QUEEN_SIDE != 0) && (all_pawns & KING_SIDE != 0);
    let almost_unwinnable = outflanking < 0 && !pawns_on_both;
    let infiltration = wksq.rank() > 3 || bksq.rank() < 4;
    let total_pawns = popcount(all_pawns) as i32;
    let passed_count = popcount(pawn_info.passed_pawns[0] | pawn_info.passed_pawns[1]) as i32;
    let npm_w = pos.state().non_pawn_material[0];
    let npm_b = pos.state().non_pawn_material[1];
    let no_npm = npm_w == 0 && npm_b == 0;

    let complexity = 9 * passed_count + 12 * total_pawns + 9 * outflanking
        + 21 * pawns_on_both as i32 + 24 * infiltration as i32
        + 51 * no_npm as i32 - 43 * almost_unwinnable as i32 - 110;

    let sign_mg = if mg > 0 { 1 } else if mg < 0 { -1 } else { 0 };
    let sign_eg = if eg > 0 { 1 } else if eg < 0 { -1 } else { 0 };
    let u = sign_mg * (complexity + 50).clamp(-mg.abs(), 0);
    let v = sign_eg * (complexity).max(-eg.abs());
    mg += u;
    eg += v;

    // Scale factor (simplified - use NORMAL=64)
    let sf = 64i32;

    (mg * phase + eg * (128 - phase) * sf / 64) / 128
}

// ============================================================================
// Main
// ============================================================================

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        eprintln!("Usage: {} <epd_file> [--epochs N] [--output FILE] [--k VALUE]", args[0]);
        eprintln!();
        eprintln!("  <epd_file>     EPD file with positions and results");
        eprintln!("  --epochs N     Maximum optimization epochs (default: 100)");
        eprintln!("  --output FILE  Output file for generated Rust code (default: tuned_params.rs)");
        eprintln!("  --k VALUE      Fixed sigmoid K value (default: auto-detect)");
        eprintln!("  --dump         Just dump current default params as Rust code and exit");
        eprintln!();
        eprintln!("EPD result format: c9 \"1.0\"; (white win), c9 \"0.5\"; (draw), c9 \"0.0\"; (black win)");
        std::process::exit(1);
    }

    // Initialize engine
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);

    // Parse arguments
    let mut epd_path = String::new();
    let mut max_epochs = 100usize;
    let mut output_file = "tuned_params.rs".to_string();
    let mut fixed_k: Option<f64> = None;
    let mut dump_only = false;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--epochs" => { i += 1; max_epochs = args[i].parse().unwrap(); }
            "--output" => { i += 1; output_file = args[i].clone(); }
            "--k" => { i += 1; fixed_k = Some(args[i].parse().unwrap()); }
            "--dump" => { dump_only = true; }
            s if !s.starts_with("--") => { epd_path = s.to_string(); }
            _ => { eprintln!("Unknown option: {}", args[i]); }
        }
        i += 1;
    }

    let mut params = EvalParams::from_defaults();

    if dump_only {
        println!("{}", params.generate_rust_code());
        return;
    }

    if epd_path.is_empty() {
        eprintln!("Error: No EPD file specified");
        std::process::exit(1);
    }

    // Load positions
    let entries = load_epd(&epd_path);
    if entries.is_empty() {
        eprintln!("No positions loaded!");
        std::process::exit(1);
    }

    // Find optimal K
    let k = match fixed_k {
        Some(v) => { eprintln!("Using fixed K = {:.4}", v); v }
        None => find_optimal_k(&entries),
    };

    // Run optimization
    let start = Instant::now();
    coordinate_descent(&entries, &mut params, k, max_epochs, Some(&output_file));
    let elapsed = start.elapsed();

    eprintln!("Optimization complete in {:.1}s", elapsed.as_secs_f64());
    eprintln!("Results written to {}", output_file);

    // Final output
    let code = params.generate_rust_code();
    fs::write(&output_file, &code).expect("Failed to write output file");
    eprintln!("Generated {} bytes of Rust code", code.len());

    // Print summary of biggest changes
    let defaults = EvalParams::from_defaults();
    let names = EvalParams::param_names();
    let mut changes: Vec<(String, f64, f64)> = Vec::new();
    for (i, name) in names.iter().enumerate().take(params.len()) {
        let d = (params.get(i) - defaults.get(i)).abs();
        if d > 0.5 {
            changes.push((name.clone(), defaults.get(i), params.get(i)));
        }
    }
    changes.sort_by(|a, b| {
        let da = (a.2 - a.1).abs();
        let db = (b.2 - b.1).abs();
        db.partial_cmp(&da).unwrap()
    });

    eprintln!("\nTop parameter changes:");
    for (name, old, new) in changes.iter().take(20) {
        eprintln!("  {:<40} {:>8.1} -> {:>8.1} ({:+.1})", name, old, new, new - old);
    }
}
