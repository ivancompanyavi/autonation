//! What lies beyond the campus's fence: the streets round it, the neighbours across them, the town and its
//! towers, the hills, and the traffic. Scenery only: nobody gets there, nothing here blocks the way and the
//! sim knows nothing of it. Also the grass that grows on the campus's own ground.
//!
//! The campus is one big block of a square town. A street runs round it, and all four go on straight out of
//! town. Neighbours stand along it, on plots 48 m wide; behind them come parks, then blocks 100 m apart, with
//! towers where the two town centres are, and hills all around.

use glam::{Quat, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI};

use crate::models::{CELL, Placed};
use crate::room::{self, bounds};
use crate::row;

/// How much of the scenery a machine can afford.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Debug)]
pub enum Detail {
    /// drawn everywhere
    All,
    /// too much for a browser
    Rich,
}

/// One model of the scenery.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Scenery {
    pub model: Placed,
    pub size: f32,
    /// from how far to how far away it shows (metres); near and far versions of a thing stand on one spot
    pub from: f32,
    pub to: f32,
    pub detail: Detail,
}

/// From the fence to the middle of the street round the campus.
const STREET: f32 = 8.0;
/// Half the width of a street with its pavements: a crossing is this square.
const KERB: f32 = 8.0;
/// Length of one piece of street.
const RUN: f32 = 32.0;
/// How far out of town the streets go, in pieces.
const OUT: i32 = 18;
/// Blocks, from middle to middle.
const BLOCK: f32 = 100.0;
/// Rows of blocks on each side.
const ROWS: i32 = 6;
/// Trees show their leaves up to here, and a few big cards from there on.
const NEAR_TREE: f32 = 70.0;

const RUN_FILE: &str = "models/street_run.gltf";
const CROSS_FILE: &str = "models/street_cross.gltf";
const LIGHT_FILE: &str = "models/street_light.gltf";
const LAMP_FILE: &str = "models/yard_lamp.gltf";
const BILLBOARD: &str = "models/city_billboard.gltf";
const HILLS: &str = "models/land_hills.gltf";
const LOFTS: &str = "models/city_lofts.gltf";
const OFFICES: &str = "models/city_offices.gltf";
const RIVAL: &str = "models/city_rival.gltf";
const STORAGE: &str = "models/city_storage.gltf";
const HOMES: &str = "models/city_homes.gltf";
const PARKING: &str = "models/city_parking.gltf";
const WORKS: &str = "models/city_works.gltf";
const BLOCKS: [&str; 4] = ["models/city_block_0.gltf", "models/city_block_1.gltf", "models/city_block_2.gltf", "models/city_block_3.gltf"];
const TOWERS: [&str; 5] =
    ["models/city_tower_0.gltf", "models/city_tower_1.gltf", "models/city_tower_2.gltf", "models/city_tower_3.gltf", "models/city_tower_4.gltf"];
/// The trees, near and far.
const TREES: [(&str, &str); 2] =
    [("models/yard_tree.gltf", "models/yard_tree_far.gltf"), ("models/yard_slim_tree.gltf", "models/yard_slim_tree_far.gltf")];
const CARS: [&str; 4] = ["models/street_car_silver.gltf", "models/street_car_blue.gltf", "models/street_van.gltf", "models/street_car_red.gltf"];

/// The neighbours, from west to east and from north to south.
const NORTH: [&str; 8] = [LOFTS, HOMES, STORAGE, OFFICES, LOFTS, RIVAL, WORKS, HOMES];
const SOUTH: [&str; 8] = [WORKS, STORAGE, HOMES, PARKING, OFFICES, LOFTS, HOMES, STORAGE];
const WEST: [&str; 5] = [WORKS, OFFICES, PARKING, LOFTS, HOMES];
const EAST: [&str; 5] = [PARKING, RIVAL, LOFTS, OFFICES, STORAGE];

/// The two town centres, where towers stand, and how far around them.
const CENTRES: [(Vec2, f32); 2] = [(Vec2::new(-330.0, -330.0), 260.0), (Vec2::new(720.0, 40.0), 230.0)];

/// A number from 0 to 1 that is always the same for the same place.
fn chance(x: i32, z: i32, what: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (z as u32).wrapping_mul(0x85EB_CA77) ^ what.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 13)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 16)) % 10_000) as f32 / 10_000.0
}

struct Town(Vec<Scenery>);

impl Town {
    fn put(&mut self, file: &'static str, x: f32, z: f32, yaw: f32) {
        self.0.push(Scenery { model: Placed { file, pos: Vec3::new(x, 0.0, z), yaw }, size: 1.0, from: 0.0, to: f32::INFINITY, detail: Detail::All });
    }

    fn tree(&mut self, kind: usize, x: f32, z: f32) {
        self.tree_of(kind, x, z, 1.0);
    }

    fn tree_of(&mut self, kind: usize, x: f32, z: f32, size: f32) {
        let (a, b) = (x.round() as i32, z.round() as i32);
        let (near, far) = TREES[kind];
        let at = |file| Placed { file, pos: Vec3::new(x, 0.0, z), yaw: chance(a, b, 1) * 2.0 * PI };
        let size = size * (0.8 + 0.4 * chance(a, b, 2));
        self.0.push(Scenery { model: at(near), size, from: 0.0, to: NEAR_TREE, detail: Detail::Rich });
        self.0.push(Scenery { model: at(far), size, from: NEAR_TREE, to: 600.0, detail: Detail::All });
    }
}

/// All of it, in the order it is laid.
pub fn scenery() -> Vec<Scenery> {
    let mut t = Town(Vec::new());
    let (lo, hi) = bounds();
    let mid = (lo + hi) / 2.0;
    // the middle lines of the four streets
    let (w, e) = (lo.x - STREET, hi.x + STREET);
    let (n, s) = (lo.y - STREET, hi.y + STREET);
    t.put(HILLS, mid.x, mid.y, 0.0);

    for x in [w, e] {
        for z in [n, s] {
            t.put(CROSS_FILE, x, z, 0.0);
            // the lights hang over whoever drives east or west
            t.put(LIGHT_FILE, x + 6.2, z + 6.2, -FRAC_PI_2);
            t.put(LIGHT_FILE, x - 6.2, z - 6.2, FRAC_PI_2);
        }
    }
    let across = ((e - w - 2.0 * KERB) / RUN).round() as i32;
    let down = ((s - n - 2.0 * KERB) / RUN).round() as i32;
    for z in [n, s] {
        for i in -OUT..across + OUT {
            // past the crossings at both ends the pieces start again
            let skip = if i < 0 { -KERB } else if i >= across { 3.0 * KERB } else { KERB };
            t.put(RUN_FILE, w + skip + (i as f32 + 0.5) * RUN, z, 0.0);
        }
    }
    // where Runway Row meets the avenue it brings its own crossing
    let at_row = |x: f32, z: f32, near: f32| row::OPEN && x == w && (z - row::MIDDLE).abs() < near;
    for x in [w, e] {
        for i in -OUT..down + OUT {
            let skip = if i < 0 { -KERB } else if i >= down { 3.0 * KERB } else { KERB };
            let z = n + skip + (i as f32 + 0.5) * RUN;
            if !at_row(x, z, 1.0) {
                t.put(RUN_FILE, x, z, FRAC_PI_2);
            }
        }
    }

    // both pavements have trees, with a lamp between every other pair, and cars stand at the kerb
    let mut avenue = |from: Vec2, to: Vec2, out: Vec2| {
        let way = (to - from).normalize();
        let count = (from.distance(to) / 16.0) as i32;
        for i in 0..=count {
            let at = from + way * (i as f32 * 16.0);
            if at_row(at.x, at.y, 20.0) {
                continue;
            }
            for side in [-1.0, 1.0] {
                let p = at + out * side * 6.0;
                t.tree(1, p.x, p.y);
                if i % 2 == 0 && i < count {
                    let p = p + way * 8.0;
                    t.put(LAMP_FILE, p.x, p.y, (-out.x * side).atan2(-out.y * side) + PI);
                }
                let (a, b) = ((at.x * side) as i32, at.y as i32);
                if i < count && chance(a, b, 3) < 0.55 {
                    let p = at + way * (3.2 + 6.4 * (chance(a, b, 4) * 1.9).floor()) + out * side * 3.9;
                    // they stand the way they drove: on the right
                    let nose = if side > 0.0 { way } else { -way };
                    let nose = if out.perp_dot(way) > 0.0 { -nose } else { nose };
                    t.put(CARS[(chance(a, b, 5) * 4.0) as usize], p.x, p.y, (-nose.x).atan2(-nose.y));
                }
            }
        }
    };
    avenue(Vec2::new(lo.x, n), Vec2::new(hi.x, n), Vec2::NEG_Y);
    avenue(Vec2::new(lo.x, s), Vec2::new(hi.x, s), Vec2::Y);
    avenue(Vec2::new(w, lo.y), Vec2::new(w, hi.y), Vec2::NEG_X);
    avenue(Vec2::new(e, lo.y), Vec2::new(e, hi.y), Vec2::X);

    // the neighbours look at the campus
    let front = STREET + 1.0;
    for i in 0..8 {
        let x = lo.x + (i as f32 + 0.5) * (hi.x - lo.x) / 8.0;
        t.put(NORTH[i], x, n - front, PI);
        t.put(SOUTH[i], x, s + front, 0.0);
    }
    for i in 0..5 {
        let z = lo.y + (i as f32 + 0.5) * (hi.y - lo.y) / 5.0;
        // the Row takes two plots
        if !(row::OPEN && (1..=2).contains(&i)) {
            t.put(WEST[i], w - front, z, -FRAC_PI_2);
        }
        t.put(EAST[i], e + front, z, FRAC_PI_2);
    }
    for p in row::trees() {
        // young ones, so that they don't hide the shops
        t.tree_of(1, p.x, p.y, 0.66);
    }
    // gardens behind its two rows of houses
    if row::OPEN {
        for i in 0..14 {
            let (x, z) = (-44.0 - 6.0 * i as f32 - 3.0 * chance(i, 0, 60), chance(i, 0, 61));
            t.tree(usize::from(i % 3 == 0), x, 38.0 + 20.0 * z);
            t.tree(usize::from(i % 4 == 0), x, 123.0 + 7.0 * z);
        }
    }
    t.put(BILLBOARD, w - 14.0, n - 14.0, -PI * 0.75);
    t.put(BILLBOARD, e + 14.0, s + 14.0, PI * 0.25);
    t.put(BILLBOARD, e + 14.0, n - 14.0, PI * 0.75);

    // parks behind them, then blocks; none stands where a street leaves town
    let columns = ((e - w) / BLOCK).round() as i32;
    let rows = 2;
    for i in -ROWS..columns + ROWS {
        for k in -ROWS..rows + ROWS {
            let x = w + (i as f32 + 0.5) * BLOCK;
            let z = match k {
                k if k < 0 => n + (k as f32 + 0.5) * BLOCK,
                k if k >= rows => s + ((k - rows) as f32 + 0.5) * BLOCK,
                k => n + (k as f32 + 0.5) * (s - n) / rows as f32,
            };
            let (beside, abreast) = ((0..columns).contains(&i), (0..rows).contains(&k));
            if beside && abreast {
                continue;
            }
            // right behind the neighbours
            let park = beside && (k == -1 || k == rows) || abreast && (i == -1 || i == columns);
            if park {
                let out = if beside { Vec2::new(0.0, if k < 0 { -30.0 } else { 30.0 }) } else { Vec2::new(if i < 0 { -30.0 } else { 30.0 }, 0.0) };
                for j in 0..9 {
                    let along = (j as f32 - 4.0) * 10.5 + 6.0 * chance(i, k, 20 + j);
                    let off = out + out.normalize() * 22.0 * (chance(i, k, 40 + j) - 0.5);
                    let p = Vec2::new(x, z) + off + if beside { Vec2::X } else { Vec2::Y } * along;
                    if !row::takes(p) {
                        t.tree(usize::from(j % 3 == 0), p.x, p.y);
                    }
                }
                continue;
            }
            let p = Vec2::new(x, z);
            let centre = CENTRES.iter().any(|&(c, r)| p.distance(c) < r * (0.55 + 0.6 * chance(i, k, 6)));
            let yaw = (chance(i, k, 7) * 4.0).floor() * FRAC_PI_2;
            let pick = chance(i, k, 8);
            if centre {
                t.put(TOWERS[(pick * 5.0) as usize], x, z, yaw);
            } else {
                // lower at the edge of town
                let far = i <= 1 - ROWS || k <= 1 - ROWS || i >= columns + ROWS - 2 || k >= rows + ROWS - 2;
                t.put(if far { BLOCKS[3] } else { BLOCKS[(pick * 4.0) as usize] }, x, z, yaw);
            }
        }
    }
    t.0
}

/// Every model file of the scenery that is drawn with this much detail, and the traffic's.
pub fn model_files(detail: Detail) -> Vec<&'static str> {
    let mut files: Vec<&'static str> = scenery().iter().filter(|s| s.detail <= detail).map(|s| s.model.file).collect();
    files.extend(CARS);
    files.sort_unstable();
    files.dedup();
    files
}

/// Where the town's ground is paved rather than grass: corners on the ground plan.
pub fn paved() -> Vec<(Vec2, Vec2)> {
    let (lo, hi) = bounds();
    let (a, b) = (lo - STREET - BLOCK, hi + STREET + BLOCK);
    let far = ROWS as f32 * BLOCK - BLOCK;
    vec![
        (a - far, Vec2::new(b.x + far, a.y)),
        (Vec2::new(a.x - far, b.y), b + far),
        (Vec2::new(a.x - far, a.y), Vec2::new(a.x, b.y)),
        (Vec2::new(b.x, a.y), Vec2::new(b.x + far, b.y)),
    ]
}

// ------------------------------------------------------------------ traffic

/// Metres a second.
const SPEED: f32 = 11.0;
/// Cars on each lane, and how far they drive before they start again, out of town.
const PER_LANE: usize = 7;

/// How many cars drive by.
pub const TRAFFIC: usize = 4 * PER_LANE;

/// The model of a car in the traffic.
pub fn car_file(i: usize) -> &'static str {
    CARS[(i * 7 + i / 5) % CARS.len()]
}

/// Where a car is at a moment (seconds): they drive along the two streets that run east and west, on the
/// right, all as fast as each other.
pub fn car_at(i: usize, now: f32) -> Placed {
    let (lo, hi) = bounds();
    let (street, east, k) = (i % 4 / 2, i % 2 == 0, i / 4);
    let z = if street == 0 { lo.y - STREET } else { hi.y + STREET };
    let length = hi.x - lo.x + 2.0 * OUT as f32 * RUN;
    let spot = (k as f32 + 0.6 * chance(i as i32, 0, 9)) / PER_LANE as f32 * length;
    let gone = (spot + now * SPEED).rem_euclid(length) - length / 2.0;
    let mid = (lo.x + hi.x) / 2.0;
    let (x, lane, yaw) = if east { (mid + gone, 1.75, -FRAC_PI_2) } else { (mid - gone, -1.75, FRAC_PI_2) };
    Placed { file: car_file(i), pos: Vec3::new(x, 0.0, z + lane), yaw }
}

// ------------------------------------------------------------------ grass

/// The kinds of lawn, one cell each.
pub const GRASS: [&str; 3] = ["models/yard_grass_0.gltf", "models/yard_grass_1.gltf", "models/yard_grass_2.gltf"];
/// The same with fewer blades, for where they can't be told apart.
pub const THIN_GRASS: [&str; 3] = ["models/yard_grass_0_far.gltf", "models/yard_grass_1_far.gltf", "models/yard_grass_2_far.gltf"];
/// Every blade is drawn up to here (metres).
pub const GRASS_THINS: f32 = 13.0;
/// Blades of grass show up to here.
pub const GRASS_REACH: f32 = 42.0;

/// The cells inside the fence where grass grows: the middle of each, which kind and how it is turned.
pub fn lawn() -> Vec<(Vec3, usize, Quat)> {
    let taken: std::collections::HashSet<(i32, i32)> = room::tiles()
        .iter()
        .map(|t| {
            let at = ((t.lo + t.hi) / 2.0 / CELL).floor();
            (at.x as i32, at.y as i32)
        })
        .collect();
    let (lo, hi) = bounds();
    let (a, b) = ((lo / CELL).round(), (hi / CELL).round());
    let mut out = Vec::new();
    for z in a.y as i32..b.y as i32 {
        for x in a.x as i32..b.x as i32 {
            // an upper floor's tiles count too: the annex and its depot stand on the ground
            if !taken.contains(&(x, z)) {
                let kind = (chance(x, z, 10) * 3.0) as usize;
                let turn = (chance(x, z, 11) * 4.0).floor() * FRAC_PI_2;
                out.push((Vec3::new(x as f32 + 0.5, 0.0, z as f32 + 0.5) * CELL - Vec3::Y * 0.05, kind, Quat::from_rotation_y(turn)));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_town_stays_outside_the_fence_and_off_the_streets() {
        let (lo, hi) = bounds();
        for s in scenery().iter().filter(|s| s.model.file != HILLS) {
            let p = s.model.pos;
            assert!(p.x < lo.x || p.x > hi.x || p.z < lo.y || p.z > hi.y, "{s:?} stands on the campus");
            if s.model.file.contains("city_block") || s.model.file.contains("city_tower") {
                for (street, at) in [(lo.x - STREET, p.x), (hi.x + STREET, p.x), (lo.y - STREET, p.z), (hi.y + STREET, p.z)] {
                    assert!((street - at).abs() >= 42.0 + KERB - 0.1 || (street - at).abs() > BLOCK, "{s:?} stands on a street");
                }
            }
        }
    }

    #[test]
    fn near_and_far_versions_meet() {
        let all = scenery();
        for s in all.iter().filter(|s| s.from > 0.0) {
            assert!(all.iter().any(|o| o.model.pos == s.model.pos && o.to == s.from && o.size == s.size), "nothing stands in for {s:?} from nearby");
        }
    }

    #[test]
    fn its_models_exist() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../game3d/assets");
        for f in model_files(Detail::Rich).into_iter().chain(GRASS).chain(THIN_GRASS) {
            assert!(assets.join(f).exists(), "{f}");
        }
        assert!(model_files(Detail::All).len() < model_files(Detail::Rich).len());
    }

    #[test]
    fn traffic_keeps_to_its_lane_and_its_distance() {
        for t in [0.0, 3.7, 100.0, 5000.0] {
            for i in 0..TRAFFIC {
                let a = car_at(i, t);
                let b = car_at(i, t + 0.1);
                let moved = b.pos - a.pos;
                // nose first
                let nose = Quat::from_rotation_y(a.yaw) * Vec3::NEG_Z;
                assert!(moved.length() > 100.0 || moved.dot(nose) > 1.0, "car {i} drives backwards");
                for j in (i % 4..i).step_by(4) {
                    assert!(car_at(j, t).pos.distance(a.pos) > 5.0, "cars {i} and {j} crash");
                }
            }
        }
        // and stands still when the game does
        assert_eq!(car_at(3, 8.0), car_at(3, 8.0));
    }

    #[test]
    fn grass_grows_only_where_nothing_is_laid() {
        let lawn = lawn();
        assert!(lawn.len() > 1000);
        for (p, _, _) in &lawn {
            assert!(room::room_at(*p + Vec3::Y).is_none(), "grass at {p} is indoors");
        }
    }
}
