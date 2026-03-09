use chess_engine::zobrist::Zobrist;

// ============================================================================
// Zobrist key generation
// ============================================================================

#[test]
fn test_zobrist_deterministic() {
    let z1 = Zobrist::new();
    let z2 = Zobrist::new();
    // Same seed -> same keys
    assert_eq!(z1.psq[1][0], z2.psq[1][0]);
    assert_eq!(z1.side, z2.side);
    assert_eq!(z1.enpassant[0], z2.enpassant[0]);
    assert_eq!(z1.castling[0], z2.castling[0]);
}

#[test]
fn test_zobrist_psq_non_zero() {
    let z = Zobrist::new();
    // Most keys should be non-zero (statistically near-impossible for rand64 to be 0)
    let mut non_zero = 0;
    for pc in 0..16 {
        for sq in 0..64 {
            if z.psq[pc][sq] != 0 {
                non_zero += 1;
            }
        }
    }
    assert!(non_zero > 1000); // Out of 1024 total, virtually all should be non-zero
}

#[test]
fn test_zobrist_psq_unique() {
    let z = Zobrist::new();
    // All psq keys should be unique (collision probability negligible for 64-bit)
    let mut keys = Vec::new();
    for pc in 0..16 {
        for sq in 0..64 {
            keys.push(z.psq[pc][sq]);
        }
    }
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), 16 * 64);
}

#[test]
fn test_zobrist_side_non_zero() {
    let z = Zobrist::new();
    assert_ne!(z.side, 0);
}

#[test]
fn test_zobrist_enpassant_unique() {
    let z = Zobrist::new();
    let mut keys: Vec<u64> = z.enpassant.to_vec();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), 8);
}

#[test]
fn test_zobrist_castling_unique() {
    let z = Zobrist::new();
    let mut keys: Vec<u64> = z.castling.to_vec();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), 16);
}

#[test]
fn test_zobrist_xor_reversible() {
    let z = Zobrist::new();
    let key = z.psq[1][0];
    let mut hash: u64 = 0;
    hash ^= key;
    assert_ne!(hash, 0);
    hash ^= key;
    assert_eq!(hash, 0);
}

#[test]
fn test_zobrist_side_toggle() {
    let z = Zobrist::new();
    let mut hash: u64 = 12345;
    let original = hash;
    hash ^= z.side;
    assert_ne!(hash, original);
    hash ^= z.side;
    assert_eq!(hash, original);
}

#[test]
fn test_zobrist_incremental_move_simulation() {
    let z = Zobrist::new();
    let piece = 1; // White pawn
    let from_sq = 12; // E2
    let to_sq = 28; // E4

    let mut key: u64 = 0;
    // Initial: piece on from_sq
    key ^= z.psq[piece][from_sq];

    // Make move: remove from source, add to destination
    key ^= z.psq[piece][from_sq];
    key ^= z.psq[piece][to_sq];
    key ^= z.side;

    // Undo move: reverse operations
    key ^= z.side;
    key ^= z.psq[piece][to_sq];
    key ^= z.psq[piece][from_sq];

    // Should be back to the initial state
    key ^= z.psq[piece][from_sq];
    assert_eq!(key, 0);
}

#[test]
fn test_zobrist_capture_simulation() {
    let z = Zobrist::new();
    let moving_piece = 1; // White pawn
    let captured_piece = 9; // Black pawn
    let from_sq = 12;
    let to_sq = 21;

    let mut key: u64 = 0;
    key ^= z.psq[moving_piece][from_sq];
    key ^= z.psq[captured_piece][to_sq];

    let initial_key = key;

    // Capture: remove moving piece from source, remove captured, add moving to dest
    key ^= z.psq[moving_piece][from_sq];
    key ^= z.psq[captured_piece][to_sq];
    key ^= z.psq[moving_piece][to_sq];
    key ^= z.side;

    assert_ne!(key, initial_key);
}
