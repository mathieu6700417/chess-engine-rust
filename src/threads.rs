// Multi-threading (Lazy SMP)
// See docs/08_multithreading.md

use crate::search::ThreadResult;
use crate::types::*;

pub fn get_best_thread(threads: &[ThreadResult]) -> usize {
    if threads.is_empty() { return 0; }

    // Check for mate: thread with best (shortest) mate wins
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

    // Check for forced loss: prefer longest loss
    let all_losing = threads.iter().all(|t| t.score <= VALUE_MATED_IN_MAX_PLY);
    if all_losing {
        let mut best_loss = 0;
        let mut best_score = threads[0].score;
        for (i, t) in threads.iter().enumerate().skip(1) {
            // Higher score = further from mate = better
            if t.score > best_score {
                best_loss = i;
                best_score = t.score;
            }
        }
        return best_loss;
    }

    let score_min = threads.iter().map(|t| t.score).min().unwrap();

    let mut votes: std::collections::HashMap<u16, i64> = std::collections::HashMap::new();

    for t in threads {
        let weight = (t.score - score_min + 14) as i64 * t.completed_depth as i64;
        *votes.entry(t.best_move.raw()).or_insert(0) += weight;
    }

    let best_move_raw = *votes.iter().max_by_key(|(_, &v)| v).unwrap().0;

    // Find the thread with this move that has the highest completed depth
    let mut best_idx = 0;
    let mut best_depth = -1;
    for (i, t) in threads.iter().enumerate() {
        if t.best_move.raw() == best_move_raw {
            // Require strictly better vote weight for short PVs (2 moves or less)
            if t.completed_depth > best_depth {
                best_idx = i;
                best_depth = t.completed_depth;
            }
        }
    }

    best_idx
}
