// Zobrist hashing
// See docs/01_representation_du_plateau.md - Hachage Zobrist

use crate::types::*;

#[derive(Clone)]
pub struct Zobrist {
    pub psq: [[Key; 64]; 16],
    pub enpassant: [Key; 8],
    pub castling: [Key; 16],
    pub side: Key,
    pub no_pawns: Key,
}

const PRNG_SEED: u64 = 1070372;

struct PRNG {
    state: u64,
}

impl PRNG {
    fn new(seed: u64) -> Self {
        PRNG { state: seed }
    }

    fn next(&mut self) -> u64 {
        self.state = self.state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.state
    }

    fn rand64(&mut self) -> u64 {
        self.next()
    }
}

impl Zobrist {
    pub fn new() -> Self {
        let mut rng = PRNG::new(PRNG_SEED);
        let mut z = Zobrist {
            psq: [[0; 64]; 16],
            enpassant: [0; 8],
            castling: [0; 16],
            side: 0,
            no_pawns: 0,
        };

        for pc in 0..16 {
            for sq in 0..64 {
                z.psq[pc][sq] = rng.rand64();
            }
        }

        for f in 0..8 {
            z.enpassant[f] = rng.rand64();
        }

        for cr in 0..16 {
            z.castling[cr] = rng.rand64();
        }

        z.side = rng.rand64();
        z.no_pawns = rng.rand64();

        z
    }
}

impl Default for Zobrist {
    fn default() -> Self {
        Self::new()
    }
}
