//! Every tunable number and the building table. No magic constants elsewhere.

use crate::types::{ItemKind, Kind};

/// Fixed simulation rate.
pub const TICKS_PER_SECOND: u32 = 20;
/// Map size in cells.
pub const MAP_WIDTH: i32 = 48;
pub const MAP_DEPTH: i32 = 48;
/// Size of one grid cell in metres (what the client uses to scale the world).
pub const CELL_METRES: f32 = 2.0;

/// Ticks an item takes to cross one belt cell (items/s = TICKS_PER_SECOND / BELT_TICKS).
pub const BELT_TICKS: u32 = 10;
/// Items a machine can hold waiting at its input.
pub const INPUT_BUFFER: usize = 2;

/// Chance (per mille) that a coder agent writes a defective code block.
pub const DEFECT_PER_MILLE: u32 = 250;
/// Share (per mille) of defective blocks that look green anyway (the hacks-the-tests quirk).
pub const FAKE_GREEN_PER_MILLE: u32 = 400;

pub struct BuildingDef {
    pub name: &'static str,
    /// Footprint is size x size cells, anchored at its minimum corner.
    pub size: i32,
    /// Height in metres, for drawing and for walking into it.
    pub height_m: f32,
    /// Whether the player collides with it.
    pub solid: bool,
    /// Ticks per work cycle (0 = no cycle).
    pub cycle_ticks: u32,
    /// What it takes in (None = takes nothing).
    pub accepts: Option<&'static [ItemKind]>,
    /// Whether it has a reject output on its right-hand side.
    pub has_reject: bool,
}

pub fn def(kind: Kind) -> &'static BuildingDef {
    match kind {
        Kind::Belt => &BELT,
        Kind::DataMine => &DATA_MINE,
        Kind::Coder => &CODER,
        Kind::Reviewer => &REVIEWER,
        Kind::ShipIt => &SHIP_IT,
        Kind::Trash => &TRASH,
    }
}

const BELT: BuildingDef = BuildingDef {
    name: "Belt",
    size: 1,
    height_m: 0.3,
    solid: false,
    cycle_ticks: BELT_TICKS,
    accepts: None,
    has_reject: false,
};
const DATA_MINE: BuildingDef = BuildingDef {
    name: "Data mine",
    size: 2,
    height_m: 3.2,
    solid: true,
    cycle_ticks: 30,
    accepts: None,
    has_reject: false,
};
const CODER: BuildingDef = BuildingDef {
    name: "Coder agent",
    size: 2,
    height_m: 2.6,
    solid: true,
    cycle_ticks: 40,
    accepts: Some(&[ItemKind::Data]),
    has_reject: false,
};
const REVIEWER: BuildingDef = BuildingDef {
    name: "Reviewer agent",
    size: 2,
    height_m: 2.8,
    solid: true,
    cycle_ticks: 20,
    accepts: Some(&[ItemKind::Code]),
    has_reject: true,
};
const SHIP_IT: BuildingDef = BuildingDef {
    name: "Ship it",
    size: 2,
    height_m: 4.0,
    solid: true,
    cycle_ticks: 0,
    accepts: Some(&[ItemKind::Code]),
    has_reject: false,
};
const TRASH: BuildingDef = BuildingDef {
    name: "Trash",
    size: 1,
    height_m: 1.4,
    solid: true,
    cycle_ticks: 0,
    accepts: Some(&[ItemKind::Data, ItemKind::Code]),
    has_reject: false,
};
