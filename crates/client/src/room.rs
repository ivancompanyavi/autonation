//! The Garage: the closed room the company starts in (Ivan, 2026-12-21: phase 1 of the quality plan).
//! Everything about it that is not a picture lives here: where each piece of the building stands,
//! where the lamps hang, what the player bumps into, and which cells the walls keep free.
//!
//! The room holds the first `COLS` x `ROWS` cells of the map, with an aisle around them for walls and
//! props. North and west the aisle lies outside the map; east and south it takes the next row of
//! cells. Two gates lead to the yard, where the rest of the map is. It is client data: the sim knows
//! nothing about it, and nothing here is saved.

use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::OnceLock;

use autonation_sim::EntityType;
use glam::{Vec2, Vec3};

use crate::models::{CELL, Placed, solid};

/// Cells of the map inside the room.
pub const COLS: i32 = 24;
pub const ROWS: i32 = 16;
/// Length of one bay: a wall panel, from column to column.
pub const BAY: f32 = 8.0;
/// Bays along the north and south walls, and along the west and east walls.
pub const BAYS_X: i32 = 13;
pub const BAYS_Z: i32 = 9;
/// The inner face of the north and west walls, in metres (the grid starts at 0).
pub const MIN: f32 = -4.6;
/// Underside of the roof.
pub const ROOF: f32 = 14.3;
/// How far a wall reaches outwards from its inner face.
const WALL: f32 = 0.6;
/// How far a column stands into the room.
const POST: f32 = 0.45;
/// Clear width and height of a gate.
const GATE: f32 = 7.0;
pub const GATE_HEIGHT: f32 = 6.2;
/// The bay with the east gate (counted from the north) and with the south gate (from the west).
const EAST_GATE: i32 = 2;
const SOUTH_GATE: i32 = 6;
/// Tall enough that nobody jumps it.
const OVERHEAD: f32 = 2.2;

/// Inner corners of the room, in metres.
pub fn inner() -> (Vec2, Vec2) {
    let lo = Vec2::splat(MIN);
    (lo, lo + Vec2::new(BAYS_X as f32, BAYS_Z as f32) * BAY)
}

/// A box the player can't walk into, on the ground.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Block {
    pub lo: Vec2,
    pub hi: Vec2,
    pub top: f32,
}

impl Block {
    fn hits(&self, p: Vec2, radius: f32) -> bool {
        p.x + radius > self.lo.x && p.x - radius < self.hi.x && p.y + radius > self.lo.y && p.y - radius < self.hi.y
    }
}

/// One model of the building.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Piece {
    pub model: Placed,
    /// part of the roof: left out of the view from above
    pub roof: bool,
}

/// A ceiling lamp that lights the floor under it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lamp {
    pub pos: Vec3,
    /// lumens
    pub lumens: f32,
    pub reach: f32,
    /// half of the cone, radians
    pub angle: f32,
    /// linear colour
    pub rgb: [f32; 3],
}

const WALL_WINDOW: &str = "models/room_wall.gltf";
const WALL_PLAIN: &str = "models/room_wall_plain.gltf";
const WALL_DOOR: &str = "models/room_wall_door.gltf";
const WALL_GATE: &str = "models/room_gate.gltf";
const POST_FILE: &str = "models/room_post.gltf";
const CORNER: &str = "models/room_corner.gltf";
const TRUSS: &str = "models/room_truss.gltf";
const ROOF_SOLID: &str = "models/room_roof.gltf";
const ROOF_LIGHT: &str = "models/room_roof_skylight.gltf";
const DUCT: &str = "models/room_duct.gltf";
const LAMP: &str = "models/room_lamp.gltf";
const SIGN: &str = "models/room_sign.gltf";

/// Lamps hang in rows of this many, north to south (the order of `Room::lamps`).
pub const LAMPS_ACROSS: usize = 4;

/// The props along the walls: file, half width and depth of what blocks the way (metres).
const PROPS: [(&str, Vec2); 13] = [
    ("models/prop_workbench.gltf", Vec2::new(2.6, 1.3)),
    ("models/prop_rack.gltf", Vec2::new(3.0, 1.3)),
    ("models/prop_lounge.gltf", Vec2::new(3.3, 2.0)),
    ("models/prop_lockers.gltf", Vec2::new(2.0, 0.8)),
    ("models/prop_electrical.gltf", Vec2::new(2.4, 0.9)),
    ("models/prop_pallets.gltf", Vec2::new(2.7, 1.4)),
    ("models/prop_forklift.gltf", Vec2::new(2.0, 0.8)),
    ("models/prop_car.gltf", Vec2::new(2.5, 1.1)),
    ("models/prop_whiteboard.gltf", Vec2::new(1.8, 0.8)),
    ("models/prop_vending.gltf", Vec2::new(1.7, 1.0)),
    ("models/prop_boxes.gltf", Vec2::new(1.6, 1.3)),
    ("models/prop_plant.gltf", Vec2::new(0.5, 0.5)),
    ("models/prop_arcade.gltf", Vec2::new(1.7, 1.1)),
];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Side {
    North,
    East,
    South,
    West,
}

impl Side {
    /// The turn that makes a model's front (-Z) face into the room.
    fn yaw(self) -> f32 {
        match self {
            Side::North => PI,
            Side::East => FRAC_PI_2,
            Side::South => 0.0,
            Side::West => -FRAC_PI_2,
        }
    }

    /// The point `along` metres from the wall's north or west end, `off` metres into the room.
    fn at(self, along: f32, off: f32) -> Vec2 {
        let (lo, hi) = inner();
        match self {
            Side::North => Vec2::new(lo.x + along, lo.y + off),
            Side::East => Vec2::new(hi.x - off, lo.y + along),
            Side::South => Vec2::new(lo.x + along, hi.y - off),
            Side::West => Vec2::new(lo.x + off, lo.y + along),
        }
    }

    fn bays(self) -> i32 {
        if matches!(self, Side::North | Side::South) { BAYS_X } else { BAYS_Z }
    }

    /// A block from `a` to `b` metres along the wall, from `near` to `far` metres into the room.
    fn block(self, a: f32, b: f32, near: f32, far: f32, top: f32) -> Block {
        let (p, q) = (self.at(a, near), self.at(b, far));
        Block { lo: p.min(q), hi: p.max(q), top }
    }

    fn panel(self, bay: i32) -> &'static str {
        match (self, bay) {
            (Side::East, EAST_GATE) | (Side::South, SOUTH_GATE) => WALL_GATE,
            // behind the sign, and where tall props stand
            (Side::North, 5..=7) | (Side::West, 4) => WALL_PLAIN,
            (Side::West, 6) | (Side::East, 6) => WALL_DOOR,
            _ => WALL_WINDOW,
        }
    }
}

/// What stands along the walls: side, metres along it, prop (index into `PROPS`).
const ALONG: [(Side, f32, usize); 27] = [
    (Side::North, 5.0, 7),
    (Side::North, 12.0, 0),
    (Side::North, 19.0, 3),
    (Side::North, 27.5, 1),
    (Side::North, 36.5, 11),
    (Side::North, 42.0, 8),
    (Side::North, 52.0, 2),
    (Side::North, 60.5, 12),
    (Side::North, 67.5, 11),
    (Side::North, 76.0, 9),
    (Side::North, 84.0, 1),
    (Side::North, 91.5, 10),
    (Side::North, 98.5, 5),
    (Side::West, 12.0, 4),
    (Side::West, 20.5, 1),
    (Side::West, 36.0, 5),
    (Side::West, 44.0, 10),
    (Side::West, 60.0, 11),
    (Side::East, 28.0, 6),
    (Side::East, 36.0, 1),
    (Side::East, 44.5, 4),
    (Side::East, 60.0, 11),
    (Side::South, 12.0, 1),
    (Side::South, 28.0, 5),
    (Side::South, 36.0, 10),
    (Side::South, 68.0, 3),
    (Side::South, 84.0, 1),
];

pub struct Room {
    pub pieces: Vec<Piece>,
    pub lamps: Vec<Lamp>,
    pub blocks: Vec<Block>,
}

/// The Garage (built once).
pub fn garage() -> &'static Room {
    static ROOM: OnceLock<Room> = OnceLock::new();
    ROOM.get_or_init(build)
}

fn build() -> Room {
    let mut r = Room { pieces: Vec::new(), lamps: Vec::new(), blocks: Vec::new() };
    let (lo, hi) = inner();
    let mut put = |file: &'static str, x: f32, y: f32, z: f32, yaw: f32, roof: bool| {
        r.pieces.push(Piece { model: Placed { file, pos: Vec3::new(x, y, z), yaw }, roof });
    };
    let sides = [Side::North, Side::East, Side::South, Side::West];
    for side in sides {
        for bay in 0..side.bays() {
            let p = side.at((bay as f32 + 0.5) * BAY, 0.0);
            put(side.panel(bay), p.x, 0.0, p.y, side.yaw(), false);
        }
        for joint in 1..side.bays() {
            let p = side.at(joint as f32 * BAY, 0.0);
            put(POST_FILE, p.x, 0.0, p.y, side.yaw(), false);
        }
    }
    for (x, z) in [(lo.x, lo.y), (hi.x, lo.y), (hi.x, hi.y), (lo.x, hi.y)] {
        put(CORNER, x, 0.0, z, 0.0, false);
    }
    let mid = (lo + hi) / 2.0;
    for joint in 1..BAYS_X {
        put(TRUSS, lo.x + joint as f32 * BAY, 0.0, mid.y, 0.0, true);
    }
    for i in 0..BAYS_X {
        let x = lo.x + (i as f32 + 0.5) * BAY;
        for k in 0..BAYS_Z {
            // two strips of skylights along the room
            let file = if k == 2 || k == 6 { ROOF_LIGHT } else { ROOF_SOLID };
            put(file, x, 0.0, lo.y + (k as f32 + 0.5) * BAY, 0.0, true);
        }
        for z in [lo.y + 2.4, hi.y - 2.4] {
            put(DUCT, x, 0.0, z, if z < mid.y { 0.0 } else { PI }, true);
        }
    }
    put(SIGN, mid.x, 0.0, lo.y, Side::North.yaw(), false);
    for (side, along, prop) in ALONG {
        let (file, half) = PROPS[prop];
        // backs stand clear of the columns and pipes
        let p = side.at(along, 0.35 + half.y);
        put(file, p.x, 0.0, p.y, side.yaw(), false);
    }
    // Lamps hang from every other truss.
    for joint in (1..BAYS_X).step_by(2) {
        for k in 0..LAMPS_ACROSS {
            let (x, z) = (lo.x + joint as f32 * BAY, lo.y + 12.0 + k as f32 * 16.0);
            put(LAMP, x, 0.0, z, 0.0, true);
            r.lamps.push(Lamp { pos: Vec3::new(x, 10.45, z), lumens: 4_200_000.0, reach: 26.0, angle: 1.15, rgb: [1.0, 0.86, 0.68] });
        }
    }

    for side in sides {
        let len = side.bays() as f32 * BAY;
        let gate = (0..side.bays()).find(|&b| side.panel(b) == WALL_GATE);
        match gate {
            Some(b) => {
                let c = gate_centre(b);
                r.blocks.push(side.block(-WALL, c - GATE / 2.0, -WALL, 0.05, ROOF));
                r.blocks.push(side.block(c + GATE / 2.0, len + WALL, -WALL, 0.05, ROOF));
            }
            None => r.blocks.push(side.block(-WALL, len + WALL, -WALL, 0.05, ROOF)),
        }
        for joint in 1..side.bays() {
            let a = joint as f32 * BAY;
            r.blocks.push(side.block(a - 0.25, a + 0.25, 0.0, POST, ROOF));
        }
    }
    for (side, along, prop) in ALONG {
        let half = PROPS[prop].1;
        r.blocks.push(side.block(along - half.x, along + half.x, 0.0, 0.35 + 2.0 * half.y, OVERHEAD));
    }
    r
}

/// Middle of a gate's opening, metres along its wall. Two rows of cells run through it.
fn gate_centre(bay: i32) -> f32 {
    (bay as f32 + 0.5) * BAY
}

/// Every model file of the room.
pub fn model_files() -> Vec<&'static str> {
    let mut files: Vec<&'static str> = garage().pieces.iter().map(|p| p.model.file).collect();
    files.sort_unstable();
    files.dedup();
    files
}

/// Would someone at `p` with feet at `feet_y` stand inside a wall, a column or a prop?
pub fn blocked(p: Vec2, feet_y: f32, radius: f32) -> bool {
    garage().blocks.iter().any(|b| feet_y < b.top && b.hits(p, radius))
}

/// Does a line of sight at this point end in a wall? (Props are too small to matter.)
pub fn hides(p: Vec3) -> bool {
    let (lo, hi) = inner();
    let inside = |m: f32| p.x > lo.x - m && p.x < hi.x + m && p.z > lo.y - m && p.z < hi.y + m;
    if !inside(WALL) {
        return false;
    }
    p.y > ROOF || (!inside(0.0) && !(p.y < GATE_HEIGHT && !blocked(Vec2::new(p.x, p.z), p.y, 0.0)))
}

/// Is this point under the Garage's roof?
pub fn indoors(p: Vec3) -> bool {
    let (lo, hi) = inner();
    p.x > lo.x && p.x < hi.x && p.z > lo.y && p.z < hi.y && p.y < ROOF
}

/// Cells of the map that the aisle and the walls take, east and south of the room's floor.
fn aisle(x: i32, y: i32) -> bool {
    (x == COLS && (0..=ROWS).contains(&y)) || (y == ROWS && (0..=COLS).contains(&x))
}

/// Rows (or columns) of cells that run through a gate: belts and lines may use them.
fn gate_lane(x: i32, y: i32) -> bool {
    let open = |bay: i32, c: i32| {
        let mid = MIN + gate_centre(bay);
        let c = (c as f32 + 0.5) * CELL;
        (c - mid).abs() + 0.8 < GATE / 2.0
    };
    (x == COLS && open(EAST_GATE, y)) || (y == ROWS && open(SOUTH_GATE, x))
}

/// Why something `size` cells wide can't stand at (x, y) because of the building, if it can't.
pub fn why_not(ty: EntityType, x: i32, y: i32, size: i32) -> Option<&'static str> {
    for cy in y..y + size {
        for cx in x..x + size {
            if !aisle(cx, cy) {
                continue;
            }
            if !gate_lane(cx, cy) {
                return Some("The wall is in the way");
            }
            if solid(ty) {
                return Some("That would block the gate");
            }
        }
    }
    None
}

/// The `n` lamps nearest to the eye, by index: the ones worth casting shadows.
pub fn nearest_lamps(eye: Vec3, n: usize) -> Vec<usize> {
    let lamps = &garage().lamps;
    let mut order: Vec<usize> = (0..lamps.len()).collect();
    order.sort_by(|&a, &b| lamps[a].pos.distance_squared(eye).total_cmp(&lamps[b].pos.distance_squared(eye)));
    order.truncate(n);
    order
}

/// Where a new game begins: feet, yaw and pitch. In front of the lounge, with one founder at the
/// whiteboard, the other on their round, and the sign over it all. The crosshair is on free floor, so
/// the first click can build.
pub const WELCOME: (Vec3, f32, f32) = (Vec3::new(45.5, 0.0, 16.5), -0.02, -0.12);

/// Painted lines on the floor, between the grid and the aisle (corners in metres).
pub fn painted_lines() -> Vec<(Vec2, Vec2)> {
    let w = 0.12;
    let far = Vec2::new(COLS as f32, ROWS as f32) * CELL;
    vec![
        (Vec2::splat(-w), Vec2::new(far.x + w, 0.0)),
        (Vec2::new(-w, far.y), far + w),
        (Vec2::new(-w, 0.0), Vec2::new(0.0, far.y)),
        (Vec2::new(far.x, 0.0), Vec2::new(far.x + w, far.y)),
    ]
}

/// How a floor cell is laid: quarter turns of its texture and how light it is, so that no two
/// neighbouring slabs look the same.
pub fn slab(x: i32, y: i32) -> (u32, f32) {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 13;
    (h % 4, 0.86 + ((h >> 8) % 100) as f32 / 100.0 * 0.20)
}

/// Where the sunlight goes, how strong it is and its linear colour: mid-morning from the south-east,
/// so it comes in through both gates, the south windows and the skylights.
pub const SUN_TOWARD: Vec3 = Vec3::new(-0.62, -0.66, -0.43);
pub const SUN_LUX: f32 = 22_000.0;
pub const SUN_RGB: [f32; 3] = [1.0, 0.89, 0.74];
