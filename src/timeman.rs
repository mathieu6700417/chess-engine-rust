// Time management
// See docs/07_gestion_du_temps.md

use crate::types::*;

pub struct TimeManager {
    pub optimum_time: i64,
    pub maximum_time: i64,
    pub best_previous_average_score: Value,
    pub previous_time_reduction: f64,
    pub best_previous_score: Value,
    pub original_time_adjust: f64,
}

impl TimeManager {
    pub fn new() -> Self {
        TimeManager {
            optimum_time: 0,
            maximum_time: 0,
            best_previous_average_score: VALUE_INFINITE,
            previous_time_reduction: 0.85,
            best_previous_score: VALUE_INFINITE,
            original_time_adjust: -1.0,
        }
    }

    pub fn init(&mut self, time_left_ms: i64, increment_ms: i64, moves_to_go: Option<i32>,
                overhead_ms: i64, ply: i32, ponder: bool) {
        let centi_mtg = if let Some(mtg) = moves_to_go {
            (mtg * 100).min(5000)
        } else {
            5051
        };

        let time_left = ((time_left_ms + (increment_ms * (centi_mtg as i64 - 100)
            - overhead_ms * (200 + centi_mtg as i64)) / 100)).max(1);

        let (opt_scale, max_scale) = if moves_to_go.is_some() {
            let opt = ((0.88 + ply as f64 / 116.4) / (centi_mtg as f64 / 100.0))
                .min(0.88 * time_left_ms as f64 / time_left as f64);
            let max = 1.3 + 0.11 * (centi_mtg as f64 / 100.0);
            (opt, max)
        } else {
            let log_time = (time_left_ms as f64 / 1000.0).log10();

            if self.original_time_adjust < 0.0 {
                self.original_time_adjust = 0.3128 * (time_left as f64).log10() - 0.4354;
            }

            let opt_constant = (0.0032116 + 0.000321123 * log_time).min(0.00508017);
            let max_constant = (3.3977 + 3.03950 * log_time).max(2.94761);

            let opt = ((0.0121431 + (ply as f64 + 2.94693_f64).powf(0.461073) * opt_constant)
                .min(0.213035 * time_left_ms as f64 / time_left as f64))
                * self.original_time_adjust;
            let max = max_constant + ply as f64 / 11.9847;
            let max = max.min(6.67704);
            (opt, max)
        };

        self.optimum_time = (opt_scale * time_left as f64) as i64;
        self.maximum_time = ((0.825179 * time_left_ms as f64 - overhead_ms as f64)
            .min(max_scale * self.optimum_time as f64)) as i64 - 10;

        if ponder {
            self.optimum_time += self.optimum_time / 4;
        }
    }

    pub fn elapsed_should_stop(&self, elapsed: i64, falling_eval: f64, time_reduction: f64,
                                instability: f64, effort: f64) -> bool {
        let total = self.optimum_time as f64 * falling_eval * time_reduction * instability * effort;
        elapsed > total.min(self.maximum_time as f64) as i64
    }

    pub fn can_start_new_iteration(&self, elapsed: i64, falling_eval: f64, time_reduction: f64,
                                    instability: f64, effort: f64) -> bool {
        let total = (self.optimum_time as f64 * falling_eval * time_reduction * instability * effort)
            .min(self.maximum_time as f64);
        elapsed as f64 <= total * 0.50
    }
}

impl Default for TimeManager {
    fn default() -> Self {
        Self::new()
    }
}

pub fn falling_eval(prev_avg_score: Value, current_score: Value, prev_iter_score: Value) -> f64 {
    let fe = (11.85 + 2.24 * (prev_avg_score - current_score) as f64
        + 0.93 * (prev_iter_score - current_score) as f64) / 100.0;
    fe.clamp(0.57, 1.70)
}

pub fn time_reduction_sigmoid(completed_depth: i32, last_best_move_depth: i32) -> f64 {
    let k = 0.51;
    let center = last_best_move_depth as f64 + 12.15;
    0.66 + 0.85 / (0.98 + (-k * (completed_depth as f64 - center)).exp())
}

pub fn instability(total_changes: f64, num_threads: f64) -> f64 {
    1.02 + 2.14 * total_changes / num_threads
}

pub fn effort(nodes_best_move: u64, nodes_total: u64) -> f64 {
    let nodes_effort = nodes_best_move * 100000 / nodes_total.max(1);
    if nodes_effort >= 93340 { 0.76 } else { 1.0 }
}
