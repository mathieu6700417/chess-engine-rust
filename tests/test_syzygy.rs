use chess_engine::syzygy::*;
use chess_engine::types::*;

// ============================================================================
// WDL score conversion
// ============================================================================

#[test]
fn test_wdl_win_to_value() {
    let v = wdl_to_value(WDLScore::Win, 0);
    assert_eq!(v, VALUE_TB);
}

#[test]
fn test_wdl_win_adjusted_by_ply() {
    let v0 = wdl_to_value(WDLScore::Win, 0);
    let v5 = wdl_to_value(WDLScore::Win, 5);
    assert_eq!(v0, VALUE_TB);
    assert_eq!(v5, VALUE_TB - 5);
    assert!(v0 > v5);
}

#[test]
fn test_wdl_loss_to_value() {
    let v = wdl_to_value(WDLScore::Loss, 0);
    assert_eq!(v, -VALUE_TB);
}

#[test]
fn test_wdl_loss_adjusted_by_ply() {
    let v0 = wdl_to_value(WDLScore::Loss, 0);
    let v5 = wdl_to_value(WDLScore::Loss, 5);
    assert_eq!(v0, -VALUE_TB);
    assert_eq!(v5, -VALUE_TB + 5);
    assert!(v0 < v5); // Less negative = better
}

#[test]
fn test_wdl_draw_to_value() {
    assert_eq!(wdl_to_value(WDLScore::Draw, 0), VALUE_DRAW);
    assert_eq!(wdl_to_value(WDLScore::Draw, 10), VALUE_DRAW);
}

#[test]
fn test_wdl_cursed_win_is_draw() {
    // Cursed win (theoretical win but draw by 50-move rule) -> draw value
    assert_eq!(wdl_to_value(WDLScore::CursedWin, 0), VALUE_DRAW);
}

#[test]
fn test_wdl_blessed_loss_is_draw() {
    // Blessed loss (theoretical loss but draw by 50-move rule) -> draw value
    assert_eq!(wdl_to_value(WDLScore::BlessedLoss, 0), VALUE_DRAW);
}

#[test]
fn test_wdl_ordering() {
    // Win > CursedWin = Draw = BlessedLoss > Loss (in value terms)
    let win = wdl_to_value(WDLScore::Win, 0);
    let draw = wdl_to_value(WDLScore::Draw, 0);
    let loss = wdl_to_value(WDLScore::Loss, 0);
    assert!(win > draw);
    assert!(draw > loss);
}

// ============================================================================
// VALUE_TB constant
// ============================================================================

#[test]
fn test_value_tb_below_mate() {
    assert!(VALUE_TB < VALUE_MATE);
    assert!(VALUE_TB < VALUE_MATE_IN_MAX_PLY);
    assert_eq!(VALUE_TB, VALUE_MATE_IN_MAX_PLY - 1);
}

#[test]
fn test_value_tb_distinguishable_from_mate() {
    // TB scores should be distinguishable from real mates
    let tb_win = wdl_to_value(WDLScore::Win, 10);
    let real_mate = VALUE_MATE - 10;
    assert!(real_mate > tb_win);
}

// ============================================================================
// Probe conditions
// ============================================================================

#[test]
fn test_should_probe_all_conditions_met() {
    let config = SyzygyConfig::default();
    assert!(should_probe(5, 1, CastlingRights::NONE, &config));
}

#[test]
fn test_should_not_probe_too_many_pieces() {
    let config = SyzygyConfig::default();
    assert!(!should_probe(8, 1, CastlingRights::NONE, &config)); // > 7
}

#[test]
fn test_should_not_probe_depth_too_shallow() {
    let mut config = SyzygyConfig::default();
    config.probe_depth = 5;
    assert!(!should_probe(5, 3, CastlingRights::NONE, &config)); // depth 3 < 5
}

#[test]
fn test_should_not_probe_with_castling() {
    let config = SyzygyConfig::default();
    assert!(!should_probe(5, 1, CastlingRights::ALL, &config));
}

#[test]
fn test_should_probe_at_limit() {
    let config = SyzygyConfig::default();
    assert!(should_probe(7, 1, CastlingRights::NONE, &config)); // Exactly at limit
}

#[test]
fn test_probe_disabled_with_limit_zero() {
    let mut config = SyzygyConfig::default();
    config.probe_limit = 0;
    assert!(!should_probe(3, 1, CastlingRights::NONE, &config));
}

// ============================================================================
// Magic bytes
// ============================================================================

#[test]
fn test_wdl_magic_bytes() {
    assert_eq!(WDL_MAGIC, [0xD7, 0x66, 0x0C, 0xA5]);
}

#[test]
fn test_dtz_magic_bytes() {
    assert_eq!(DTZ_MAGIC, [0x71, 0xE8, 0x23, 0x5D]);
}

#[test]
fn test_magics_are_different() {
    assert_ne!(WDL_MAGIC, DTZ_MAGIC);
}

// ============================================================================
// Hash table size
// ============================================================================

#[test]
fn test_tb_hash_size() {
    assert_eq!(TB_HASH_SIZE, 4096);
    // 12 bits of material key
    assert_eq!(TB_HASH_SIZE, 1 << 12);
}

// ============================================================================
// Configuration defaults
// ============================================================================

#[test]
fn test_syzygy_config_defaults() {
    let config = SyzygyConfig::default();
    assert_eq!(config.path, "");
    assert_eq!(config.probe_depth, 1);
    assert!(config.fifty_move_rule);
    assert_eq!(config.probe_limit, 7);
}

// ============================================================================
// Root probing (conceptual)
// ============================================================================

#[test]
fn test_tb_root_sorting_order() {
    // Moves are sorted by: WDL descending, then DTZ ascending
    let mut moves: Vec<(i32, i32)> = vec![
        (2, 10),  // Win, DTZ 10
        (2, 5),   // Win, DTZ 5 (faster win)
        (0, 0),   // Draw
        (-2, 8),  // Loss
        (2, 3),   // Win, DTZ 3 (fastest)
    ];

    moves.sort_by(|a, b| {
        b.0.cmp(&a.0).then(a.1.cmp(&b.1))
    });

    assert_eq!(moves[0], (2, 3));   // Best: fastest win
    assert_eq!(moves[1], (2, 5));
    assert_eq!(moves[2], (2, 10));
    assert_eq!(moves[3], (0, 0));   // Draw
    assert_eq!(moves[4], (-2, 8));  // Loss
}
