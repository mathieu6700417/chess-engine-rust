// Syzygy tablebase probing
// See docs/09_tables_de_syzygy.md

use crate::types::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WDLScore {
    Loss = -2,
    BlessedLoss = -1,
    Draw = 0,
    CursedWin = 1,
    Win = 2,
}

pub fn wdl_to_value(wdl: WDLScore, ply: i32) -> Value {
    match wdl {
        WDLScore::Win => VALUE_TB - ply,
        WDLScore::CursedWin => VALUE_DRAW,
        WDLScore::Draw => VALUE_DRAW,
        WDLScore::BlessedLoss => VALUE_DRAW,
        WDLScore::Loss => -VALUE_TB + ply,
    }
}

pub struct SyzygyConfig {
    pub path: String,
    pub probe_depth: i32,
    pub fifty_move_rule: bool,
    pub probe_limit: i32,
}

impl Default for SyzygyConfig {
    fn default() -> Self {
        SyzygyConfig {
            path: String::new(),
            probe_depth: 1,
            fifty_move_rule: true,
            probe_limit: 7,
        }
    }
}

pub fn should_probe(piece_count: i32, depth: i32, castling_rights: CastlingRights,
                     config: &SyzygyConfig) -> bool {
    piece_count <= config.probe_limit
        && depth >= config.probe_depth
        && castling_rights == CastlingRights::NONE
}

pub const WDL_MAGIC: [u8; 4] = [0xD7, 0x66, 0x0C, 0xA5];
pub const DTZ_MAGIC: [u8; 4] = [0x71, 0xE8, 0x23, 0x5D];
pub const TB_HASH_SIZE: usize = 4096;
