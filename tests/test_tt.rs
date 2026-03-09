use chess_engine::tt::*;
use chess_engine::types::*;

// ============================================================================
// TTEntry encoding/decoding
// ============================================================================

#[test]
fn test_tt_entry_default() {
    let entry = TTEntry::default();
    assert_eq!(entry.key16, 0);
    assert_eq!(entry.depth8, 0);
    assert_eq!(entry.gen_bound8, 0);
    assert_eq!(entry.move16, 0);
    assert_eq!(entry.value16, 0);
    assert_eq!(entry.eval16, 0);
}

#[test]
fn test_tt_entry_bound_decoding() {
    let mut entry = TTEntry::default();
    entry.gen_bound8 = Bound::Exact as u8;
    assert_eq!(entry.bound(), Bound::Exact);

    entry.gen_bound8 = Bound::Lower as u8;
    assert_eq!(entry.bound(), Bound::Lower);

    entry.gen_bound8 = Bound::Upper as u8;
    assert_eq!(entry.bound(), Bound::Upper);

    entry.gen_bound8 = Bound::None as u8;
    assert_eq!(entry.bound(), Bound::None);
}

#[test]
fn test_tt_entry_pv_flag() {
    let mut entry = TTEntry::default();
    entry.gen_bound8 = (1 << 2) | Bound::Exact as u8;
    assert!(entry.is_pv());

    entry.gen_bound8 = Bound::Exact as u8;
    assert!(!entry.is_pv());
}

#[test]
fn test_tt_entry_generation() {
    let mut entry = TTEntry::default();
    entry.gen_bound8 = GENERATION_DELTA | Bound::Exact as u8;
    assert_eq!(entry.generation(), GENERATION_DELTA);

    entry.gen_bound8 = (3 * GENERATION_DELTA) | Bound::Lower as u8;
    assert_eq!(entry.generation(), 3 * GENERATION_DELTA);
}

#[test]
fn test_tt_entry_depth_with_offset() {
    let mut entry = TTEntry::default();
    // depth8 stores depth - DEPTH_ENTRY_OFFSET
    // So depth8 = 10 -> depth = 10 + DEPTH_ENTRY_OFFSET = 10 + (-7) = 3
    entry.depth8 = 10;
    assert_eq!(entry.depth(), 10 + DEPTH_ENTRY_OFFSET);
}

#[test]
fn test_tt_entry_save() {
    let mut entry = TTEntry::default();
    let key: Key = 0xDEADBEEF12345678;
    let m = Move::new(Square::E2, Square::E4);

    entry.save(key, 100, true, Bound::Exact, 10, m, 50, 0);

    assert_eq!(entry.key16, key as u16);
    assert_eq!(entry.value(), 100);
    assert_eq!(entry.eval(), 50);
    assert_eq!(entry.mv(), m);
    assert_eq!(entry.bound(), Bound::Exact);
    assert!(entry.is_pv());
    assert_eq!(entry.depth(), 10);
}

#[test]
fn test_tt_entry_save_preserves_move_on_key_match() {
    let mut entry = TTEntry::default();
    let key: Key = 0x1234;
    let m1 = Move::new(Square::E2, Square::E4);
    let m2 = Move::NONE;

    entry.save(key, 100, false, Bound::Lower, 10, m1, 50, 0);
    assert_eq!(entry.mv(), m1);

    // Save with NONE move but same key -> should preserve old move
    entry.save(key, 200, false, Bound::Lower, 12, m2, 60, 0);
    assert_eq!(entry.mv(), m1);
}

// ============================================================================
// TTCluster structure
// ============================================================================

#[test]
fn test_cluster_size() {
    assert_eq!(CLUSTER_SIZE, 3);
    assert_eq!(std::mem::size_of::<TTCluster>(), 32);
}

#[test]
fn test_cluster_default() {
    let cluster = TTCluster::default();
    for entry in &cluster.entries {
        assert_eq!(entry.key16, 0);
    }
}

// ============================================================================
// Transposition Table
// ============================================================================

#[test]
fn test_tt_creation() {
    let tt = TranspositionTable::new(1); // 1 MB
    assert!(tt.cluster_count > 0);
    assert_eq!(tt.generation, 0);
}

#[test]
fn test_tt_probe_miss() {
    let tt = TranspositionTable::new(1);
    let (found, _) = tt.probe(0x123456789ABCDEF0);
    assert!(!found);
}

#[test]
fn test_tt_store_and_probe_hit() {
    let mut tt = TranspositionTable::new(1);
    let key: Key = 0x123456789ABCDEF0;
    let m = Move::new(Square::E2, Square::E4);

    tt.store(key, 150, true, Bound::Exact, 10, m, 100);

    let (found, data) = tt.probe(key);
    assert!(found);
    let entry = data.unwrap();
    assert_eq!(entry.value(), 150);
    assert_eq!(entry.eval(), 100);
    assert_eq!(entry.mv(), m);
    assert_eq!(entry.bound(), Bound::Exact);
}

#[test]
fn test_tt_store_different_keys() {
    let mut tt = TranspositionTable::new(1);
    let key1: Key = 0x1111111111111111;
    let key2: Key = 0x2222222222222222;
    let m1 = Move::new(Square::E2, Square::E4);
    let m2 = Move::new(Square::D2, Square::D4);

    tt.store(key1, 100, false, Bound::Lower, 8, m1, 50);
    tt.store(key2, 200, false, Bound::Upper, 10, m2, 80);

    let (f1, d1) = tt.probe(key1);
    let (f2, d2) = tt.probe(key2);

    assert!(f1);
    assert!(f2);
    assert_eq!(d1.unwrap().value(), 100);
    assert_eq!(d2.unwrap().value(), 200);
}

#[test]
fn test_tt_new_search_increments_generation() {
    let mut tt = TranspositionTable::new(1);
    assert_eq!(tt.generation, 0);
    tt.new_search();
    assert_eq!(tt.generation, GENERATION_DELTA);
    tt.new_search();
    assert_eq!(tt.generation, 2 * GENERATION_DELTA);
}

#[test]
fn test_tt_clear() {
    let mut tt = TranspositionTable::new(1);
    let key: Key = 0x123456789ABCDEF0;
    tt.store(key, 100, false, Bound::Exact, 10, Move::new(Square::E2, Square::E4), 50);
    tt.new_search();
    tt.clear();

    let (found, _) = tt.probe(key);
    assert!(!found);
    assert_eq!(tt.generation, 0);
}

#[test]
fn test_tt_hashfull_empty() {
    let tt = TranspositionTable::new(1);
    assert_eq!(tt.hashfull(), 0);
}

#[test]
fn test_tt_hashfull_after_stores() {
    let mut tt = TranspositionTable::new(1);
    // Store many entries
    for i in 0..1000u64 {
        let key = i * 0x123456789;
        tt.store(key, i as Value, false, Bound::Lower, 5, Move::NONE, 0);
    }
    let hf = tt.hashfull();
    assert!(hf > 0);
    assert!(hf <= 1000);
}

// ============================================================================
// Relative age
// ============================================================================

#[test]
fn test_relative_age_same_generation() {
    let gen = GENERATION_DELTA * 5;
    let entry_gen_bound = gen | Bound::Exact as u8;
    assert_eq!(relative_age(gen, entry_gen_bound), 0);
}

#[test]
fn test_relative_age_one_generation_old() {
    let current = GENERATION_DELTA * 5;
    let old = GENERATION_DELTA * 4 | Bound::Lower as u8;
    let age = relative_age(current, old);
    assert_eq!(age, GENERATION_DELTA);
}

#[test]
fn test_relative_age_wraps() {
    // Test wrapping behavior
    let current = 0; // Wrapped around
    let old = GENERATION_DELTA * 30 | Bound::Exact as u8;
    let age = relative_age(current, old);
    assert!(age > 0);
}

// ============================================================================
// Generation constants
// ============================================================================

#[test]
fn test_generation_constants() {
    assert_eq!(GENERATION_DELTA, 8);
    assert_eq!(GENERATION_CYCLE, 263);
    assert_eq!(GENERATION_MASK, 0xF8);
}

#[test]
fn test_generation_mask_preserves_high_bits() {
    let gen_bound = 0b11111_0_11u8; // gen=31*8=248, pv=0, bound=3
    assert_eq!(gen_bound & GENERATION_MASK, 0xF8);
    assert_eq!(gen_bound & 3, 3);
}

// ============================================================================
// Replacement strategy
// ============================================================================

#[test]
fn test_deeper_entry_replaces_shallower() {
    let mut tt = TranspositionTable::new(1);
    let key: Key = 0xAAAABBBBCCCCDDDD;

    // Store shallow entry
    tt.store(key, 50, false, Bound::Lower, 3, Move::new(Square::E2, Square::E4), 30);
    // Store deeper entry with same key
    tt.store(key, 100, false, Bound::Lower, 10, Move::new(Square::D2, Square::D4), 60);

    let (found, data) = tt.probe(key);
    assert!(found);
    let entry = data.unwrap();
    assert_eq!(entry.depth(), 10);
    assert_eq!(entry.value(), 100);
}

#[test]
fn test_exact_bound_always_replaces() {
    let mut tt = TranspositionTable::new(1);
    let key: Key = 0xAAAABBBBCCCCDDDD;

    // Store deep entry
    tt.store(key, 200, false, Bound::Lower, 20, Move::new(Square::E2, Square::E4), 100);
    // Exact bound replaces even if shallower
    tt.store(key, 50, false, Bound::Exact, 5, Move::new(Square::D2, Square::D4), 30);

    let (found, data) = tt.probe(key);
    assert!(found);
    let entry = data.unwrap();
    assert_eq!(entry.bound(), Bound::Exact);
}

// ============================================================================
// Dimensioning
// ============================================================================

#[test]
fn test_tt_minimum_size() {
    let tt = TranspositionTable::new(1);
    assert!(tt.cluster_count >= 1);
}

#[test]
fn test_tt_cluster_alignment() {
    // TTCluster should be 32 bytes (cache-line friendly)
    assert_eq!(std::mem::size_of::<TTCluster>(), 32);
}

#[test]
fn test_tt_entry_size() {
    // TTEntry should be 10 bytes
    assert_eq!(std::mem::size_of::<TTEntry>(), 10);
}
