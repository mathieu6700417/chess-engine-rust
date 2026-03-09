// Multi-threading (Lazy SMP)
// See docs/08_multithreading.md

use crate::types::*;

pub struct ThreadVote {
    pub best_move: Move,
    pub score: Value,
    pub completed_depth: i32,
    pub pv_length: usize,
}

pub fn get_best_thread(threads: &[ThreadVote]) -> usize {
    if threads.is_empty() { return 0; }

    // Check for mate
    for (i, t) in threads.iter().enumerate() {
        if t.score >= VALUE_MATE_IN_MAX_PLY {
            let mut best_mate = i;
            let mut best_score = t.score;
            for (j, t2) in threads.iter().enumerate() {
                if t2.score >= VALUE_MATE_IN_MAX_PLY && t2.score > best_score {
                    best_mate = j;
                    best_score = t2.score;
                }
            }
            return best_mate;
        }
    }

    let score_min = threads.iter().map(|t| t.score).min().unwrap();

    let mut votes: std::collections::HashMap<u16, i64> = std::collections::HashMap::new();

    for t in threads {
        let weight = (t.score - score_min + 14) as i64 * t.completed_depth as i64;
        *votes.entry(t.best_move.raw()).or_insert(0) += weight;
    }

    let best_move = *votes.iter().max_by_key(|(_, &v)| v).unwrap().0;

    threads.iter().position(|t| t.best_move.raw() == best_move).unwrap_or(0)
}
