//! Plain-data game state. Everything here serialises to JSON; nothing derived is saved.

use serde::{Deserialize, Serialize};

/// 0 = north (-z), 1 = east (+x), 2 = south (+z), 3 = west (-x).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Dir {
    N,
    E,
    S,
    W,
}

impl Dir {
    pub const ALL: [Dir; 4] = [Dir::N, Dir::E, Dir::S, Dir::W];
    pub fn cw(self) -> Dir {
        match self {
            Dir::N => Dir::E,
            Dir::E => Dir::S,
            Dir::S => Dir::W,
            Dir::W => Dir::N,
        }
    }
    pub fn opposite(self) -> Dir {
        self.cw().cw()
    }
    pub fn delta(self) -> (i32, i32) {
        match self {
            Dir::N => (0, -1),
            Dir::E => (1, 0),
            Dir::S => (0, 1),
            Dir::W => (-1, 0),
        }
    }
    /// Yaw in quarter turns clockwise from north, for renderers.
    pub fn quarter_turns(self) -> u8 {
        match self {
            Dir::N => 0,
            Dir::E => 1,
            Dir::S => 2,
            Dir::W => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    Belt,
    DataMine,
    Coder,
    Reviewer,
    ShipIt,
    Trash,
}

impl Kind {
    pub const ALL: [Kind; 6] = [
        Kind::Belt,
        Kind::DataMine,
        Kind::Coder,
        Kind::Reviewer,
        Kind::ShipIt,
        Kind::Trash,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemKind {
    Data,
    Code,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub id: u32,
    pub kind: ItemKind,
    pub defective: bool,
    /// Defective, but looks exactly like a good block.
    pub fake_green: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entity {
    pub id: u32,
    pub kind: Kind,
    /// Anchor cell (minimum corner of the footprint).
    pub x: i32,
    pub z: i32,
    pub dir: Dir,
    /// Belts: the item on this cell. Machines: items waiting at the input.
    pub input: Vec<Item>,
    /// Machines: finished item waiting to leave, and which port it uses.
    pub output: Option<(Item, Port)>,
    /// Belts: ticks the item has spent on the cell. Machines: work progress.
    pub progress: u32,
    pub working: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Port {
    Out,
    Reject,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stats {
    pub shipped: u32,
    /// Shipped code blocks that were secretly defective (fake-green blocks).
    pub bugs_in_production: u32,
    pub rejected: u32,
    pub trashed: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub tick: u64,
    pub rng: u64,
    pub next_id: u32,
    pub entities: Vec<Entity>,
    pub stats: Stats,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    Place { kind: Kind, x: i32, z: i32, dir: Dir },
    Remove { x: i32, z: i32 },
    Rotate { x: i32, z: i32 },
}
