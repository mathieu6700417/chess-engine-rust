// Transposition table
// See docs/05_table_de_transposition.md

use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicU8, Ordering};

use crate::types::*;

pub const CLUSTER_SIZE: usize = 3;
pub const GENERATION_DELTA: u8 = 8;
pub const GENERATION_CYCLE: u16 = 263;
pub const GENERATION_MASK: u8 = 0xF8;

#[derive(Clone, Copy, Default)]
pub struct TTEntry {
    pub key16: u16,
    pub depth8: u8,
    pub gen_bound8: u8,
    pub move16: u16,
    pub value16: i16,
    pub eval16: i16,
}

impl TTEntry {
    pub fn bound(&self) -> Bound {
        match self.gen_bound8 & 3 {
            0 => Bound::None,
            1 => Bound::Upper,
            2 => Bound::Lower,
            3 => Bound::Exact,
            _ => unreachable!(),
        }
    }

    pub fn is_pv(&self) -> bool {
        (self.gen_bound8 >> 2) & 1 != 0
    }

    pub fn generation(&self) -> u8 {
        self.gen_bound8 & GENERATION_MASK
    }

    pub fn depth(&self) -> Depth {
        self.depth8 as Depth + DEPTH_ENTRY_OFFSET
    }

    pub fn value(&self) -> Value {
        self.value16 as Value
    }

    pub fn eval(&self) -> Value {
        self.eval16 as Value
    }

    pub fn mv(&self) -> Move {
        Move(self.move16)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn save(&mut self, k: Key, v: Value, pv: bool, b: Bound, d: Depth, m: Move, ev: Value, gen: u8) {
        let k16 = k as u16;

        if m != Move::NONE || k16 != self.key16 {
            self.move16 = m.raw();
        }

        if b == Bound::Exact
            || k16 != self.key16
            || (d - DEPTH_ENTRY_OFFSET) as u8 + 2 * pv as u8 > self.depth8.wrapping_sub(4)
            || relative_age(gen, self.gen_bound8) != 0
        {
            self.key16 = k16;
            self.depth8 = (d - DEPTH_ENTRY_OFFSET) as u8;
            self.gen_bound8 = gen | (pv as u8) << 2 | b as u8;
            self.value16 = v as i16;
            self.eval16 = ev as i16;
        }
    }
}

pub fn relative_age(current_gen: u8, entry_gen_bound: u8) -> u8 {
    ((GENERATION_CYCLE + current_gen as u16 - entry_gen_bound as u16) as u8) & GENERATION_MASK
}

#[derive(Clone)]
pub struct TTCluster {
    pub entries: [TTEntry; CLUSTER_SIZE],
    pub _padding: [u8; 2],
}

impl Default for TTCluster {
    fn default() -> Self {
        TTCluster {
            entries: [TTEntry::default(); CLUSTER_SIZE],
            _padding: [0; 2],
        }
    }
}

pub struct TranspositionTable {
    clusters: Vec<UnsafeCell<TTCluster>>,
    pub cluster_count: usize,
    generation: AtomicU8,
}

// SAFETY: TT is designed for lock-free concurrent access with benign data races,
// following the Stockfish approach. Multiple threads may read/write the same cluster
// concurrently; torn reads/writes are acceptable as the search validates entries
// via key verification and bound checking.
unsafe impl Sync for TranspositionTable {}
unsafe impl Send for TranspositionTable {}

impl TranspositionTable {
    pub fn new(mb: usize) -> Self {
        let cluster_count = (mb * 1024 * 1024) / std::mem::size_of::<TTCluster>();
        let cluster_count = cluster_count.max(1);
        let mut clusters = Vec::with_capacity(cluster_count);
        for _ in 0..cluster_count {
            clusters.push(UnsafeCell::new(TTCluster::default()));
        }
        TranspositionTable {
            clusters,
            cluster_count,
            generation: AtomicU8::new(0),
        }
    }

    pub fn new_search(&self) {
        let old = self.generation.load(Ordering::Relaxed);
        self.generation.store(old.wrapping_add(GENERATION_DELTA), Ordering::Relaxed);
    }

    pub fn generation(&self) -> u8 {
        self.generation.load(Ordering::Relaxed)
    }

    fn cluster_index(&self, key: Key) -> usize {
        ((key as u128 * self.cluster_count as u128) >> 64) as usize
    }

    pub fn prefetch(&self, key: Key) {
        let idx = self.cluster_index(key);
        let ptr = self.clusters[idx].get() as *const u8;
        #[cfg(target_arch = "x86_64")]
        unsafe {
            std::arch::x86_64::_mm_prefetch(ptr as *const i8, std::arch::x86_64::_MM_HINT_T0);
        }
        #[cfg(target_arch = "aarch64")]
        unsafe {
            std::arch::asm!("prfm pldl1keep, [{ptr}]", ptr = in(reg) ptr);
        }
    }

    pub fn probe(&self, key: Key) -> (bool, Option<TTEntry>) {
        let idx = self.cluster_index(key);
        let key16 = key as u16;
        // SAFETY: Benign data races - reads may see partially written data,
        // but the search handles this safely via key verification.
        let cluster = unsafe { &*self.clusters[idx].get() };

        for entry in &cluster.entries {
            if entry.key16 == key16 {
                return (true, Some(*entry));
            }
        }

        (false, None)
    }

    /// Store an entry in the TT. Takes `&self` for concurrent access.
    #[allow(clippy::too_many_arguments)]
    pub fn store(&self, key: Key, value: Value, pv: bool, bound: Bound, depth: Depth, m: Move, eval: Value) {
        let idx = self.cluster_index(key);
        let key16 = key as u16;
        let gen = self.generation();

        // SAFETY: Benign data races - multiple threads may write to the same cluster.
        let cluster = unsafe { &mut *self.clusters[idx].get() };

        // Find matching entry or weakest entry
        let mut replace_idx = 0;
        let mut min_val = i32::MAX;

        for (i, entry) in cluster.entries.iter().enumerate() {
            if entry.key16 == key16 {
                replace_idx = i;
                break;
            }
            let val = entry.depth8 as i32 - relative_age(gen, entry.gen_bound8) as i32;
            if val < min_val {
                min_val = val;
                replace_idx = i;
            }
        }

        cluster.entries[replace_idx].save(key, value, pv, bound, depth, m, eval, gen);
    }

    pub fn hashfull(&self) -> i32 {
        let gen = self.generation();
        let mut count = 0;
        let sample = self.cluster_count.min(1000);
        for i in 0..sample {
            // SAFETY: Benign data races on read.
            let cluster = unsafe { &*self.clusters[i].get() };
            for entry in &cluster.entries {
                if entry.depth8 != 0 && relative_age(gen, entry.gen_bound8) == 0 {
                    count += 1;
                }
            }
        }
        count * 1000 / (sample as i32 * CLUSTER_SIZE as i32)
    }

    /// Clear the TT. Only call when no search is active.
    pub fn clear(&self) {
        for cell in &self.clusters {
            // SAFETY: Only called when no search threads are running.
            unsafe {
                *cell.get() = TTCluster::default();
            }
        }
        self.generation.store(0, Ordering::Relaxed);
    }
}
