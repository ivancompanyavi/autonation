//! A robot pedestrian for Runway Row: it walks the street with the player's own legs, with every number of
//! closed rounds, and looks for what a visitor would trip over: ways that are shut, pockets nobody gets out
//! of, things one walks through and walls nobody sees.

use std::collections::{BTreeMap, VecDeque};
use std::f32::consts::TAU;
use std::path::Path;
use std::sync::OnceLock;

use autonation_client::library;
use autonation_client::models::Placed;
use autonation_client::player::{Player, RADIUS};
use autonation_client::room::{self, Block, Deeds, When};
use autonation_client::row::{self, ROUNDS};
use glam::{Mat4, Quat, Vec2, Vec3};

/// The street and the corner of the campus behind its gate: all the robot knows of the world.
const LO: Vec2 = Vec2::new(-118.0, 70.0);
const HI: Vec2 = Vec2::new(36.0, 119.0);
/// Where it comes from, inside the campus.
const HOME: Vec2 = Vec2::new(30.0, 92.0);
/// Metres between two places where it thinks of standing.
const GRID: f32 = 0.1;
/// Metres between two places where it looks whether something is there.
const FINE: f32 = 0.05;
/// How tall it is.
const BODY: f32 = 1.8;
const WALK_SPEED: f32 = 6.0;

fn deeds(closed: u8) -> Deeds {
    Deeds::ALL.after(closed)
}

fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}

/// Random numbers that are the same every time.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    fn below(&mut self, n: usize) -> usize {
        ((self.roll() * n as f32) as usize).min(n - 1)
    }
}

// ------------------------------------------------------------------ maps

/// A yes or no for every place of a grid over the street.
#[derive(Clone)]
struct Map {
    cell: f32,
    w: usize,
    h: usize,
    yes: Vec<bool>,
}

impl Map {
    fn new(cell: f32) -> Map {
        let size = (HI - LO) / cell;
        let (w, h) = (size.x.round() as usize + 1, size.y.round() as usize + 1);
        Map { cell, w, h, yes: vec![false; w * h] }
    }

    fn at(&self, i: usize) -> Vec2 {
        LO + Vec2::new((i % self.w) as f32, (i / self.w) as f32) * self.cell
    }

    fn index(&self, p: Vec2) -> Option<usize> {
        let c = ((p - LO) / self.cell).round();
        (c.x >= 0.0 && c.y >= 0.0 && c.x < self.w as f32 && c.y < self.h as f32).then(|| c.y as usize * self.w + c.x as usize)
    }

    fn has(&self, p: Vec2) -> bool {
        self.index(p).is_some_and(|i| self.yes[i])
    }

    fn neighbours(&self, i: usize) -> impl Iterator<Item = usize> {
        let (x, w, n) = (i % self.w, self.w, self.yes.len());
        [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), i.checked_sub(w), (i + w < n).then_some(i + w)].into_iter().flatten()
    }

    /// Everything less than about `by` metres away as well, to each side.
    fn grown(&self, by: f32) -> Map {
        let reach = (by / self.cell).round() as usize;
        let mut out = self.clone();
        for (step, len, lines, next) in [(1, self.w, self.h, self.w), (self.w, self.h, self.w, 1)] {
            let from = out.yes.clone();
            for line in 0..lines {
                for k in (0..len).filter(|k| from[line * next + k * step]) {
                    for near in k.saturating_sub(reach)..=(k + reach).min(len - 1) {
                        out.yes[line * next + near * step] = true;
                    }
                }
            }
        }
        out
    }

    /// The way from one place to another over the places that say yes, the shortest there is.
    fn way(&self, from: Vec2, to: Vec2) -> Option<Vec<Vec2>> {
        let (start, end) = (self.index(from)?, self.index(to)?);
        let mut before = vec![usize::MAX; self.yes.len()];
        before[end] = end;
        let mut open = VecDeque::from([end]);
        while let Some(i) = open.pop_front().filter(|_| before[start] == usize::MAX) {
            for n in self.neighbours(i).filter(|&n| self.yes[n]) {
                if before[n] == usize::MAX {
                    before[n] = i;
                    open.push_back(n);
                }
            }
        }
        if before[start] == usize::MAX {
            return None;
        }
        let mut way = vec![self.at(start)];
        let mut i = start;
        while i != end {
            i = before[i];
            way.push(self.at(i));
        }
        Some(way)
    }
}

/// The street with so many rounds closed: what is solid, where one can stand, and where one gets from home.
struct Street {
    blocks: Vec<Block>,
    free: Map,
    reached: Map,
}

fn streets() -> &'static [Street] {
    static STREETS: OnceLock<Vec<Street>> = OnceLock::new();
    STREETS.get_or_init(|| (0..=ROUNDS).map(survey).collect())
}

fn survey(closed: u8) -> Street {
    let near = |b: &&Block| b.lo.x < HI.x && b.hi.x > LO.x && b.lo.z < HI.y && b.hi.z > LO.y && b.lo.y < BODY && b.hi.y > 0.0;
    let blocks: Vec<Block> = room::campus().blocks.iter().filter(near).filter(|b| deeds(closed).holds(b.when)).copied().collect();
    let mut free = Map::new(GRID);
    for i in 0..free.yes.len() {
        free.yes[i] = room::within(free.at(i), RADIUS);
    }
    for b in &blocks {
        let (lo, hi) = (flat(b.lo) - RADIUS, flat(b.hi) + RADIUS);
        let first = ((lo - LO) / GRID).floor().max(Vec2::ZERO).as_usizevec2();
        let last = ((hi - LO) / GRID).ceil().as_usizevec2();
        for z in first.y..=last.y.min(free.h - 1) {
            for x in first.x..=last.x.min(free.w - 1) {
                let p = LO + Vec2::new(x as f32, z as f32) * GRID;
                if p.cmpgt(lo).all() && p.cmplt(hi).all() {
                    free.yes[z * free.w + x] = false;
                }
            }
        }
    }
    let mut reached = Map::new(GRID);
    let start = free.index(HOME).unwrap();
    assert!(free.yes[start], "something stands on the robot's home");
    reached.yes[start] = true;
    let mut open = vec![start];
    while let Some(i) = open.pop() {
        for n in free.neighbours(i).filter(|&n| free.yes[n]) {
            if !reached.yes[n] {
                reached.yes[n] = true;
                open.push(n);
            }
        }
    }
    Street { blocks, free, reached }
}

/// All that stands in the street, with the gate that leads there.
fn things() -> Vec<(Placed, When)> {
    let gate = room::campus().pieces.iter().filter(|p| p.model.file.ends_with("fence_gate.gltf")).map(|p| (p.model, p.when));
    row::pieces().into_iter().chain(gate).collect()
}

/// What to call the solid thing at a place, for whoever has to mend it.
fn name_at(p: Vec2, closed: u8) -> &'static str {
    let hit = |at: Placed| library::solids(at).iter().any(|(lo, hi)| p.cmpgt(flat(*lo) - RADIUS).all() && p.cmplt(flat(*hi) + RADIUS).all());
    things().into_iter().find(|(at, when)| deeds(closed).holds(*when) && hit(*at)).map_or("something of the campus", |(at, _)| at.file)
}

/// Fail with all there is to mend, not only with the first of it.
fn none_of(faults: BTreeMap<String, String>) {
    let list: Vec<String> = faults.into_iter().map(|(what, more)| format!("{what}: {more}")).collect();
    assert!(list.is_empty(), "{} faults:\n{}", list.len(), list.join("\n"));
}

// ------------------------------------------------------------------ on foot

/// Walk along a way, as someone with a steady hand would. Where it ends if the way is shut after all.
fn follow(p: &mut Player, way: &[Vec2], closed: u8) -> Result<(), Vec2> {
    for &to in way {
        for tries in 0.. {
            let d = to - flat(p.feet);
            if d.length() < 0.02 {
                break;
            }
            if tries > 20 {
                return Err(flat(p.feet));
            }
            p.yaw = (-d.x).atan2(-d.y);
            p.walk((d.length() / WALK_SPEED).min(1.0 / 60.0), Vec2::Y, false, false, deeds(closed), |_, _| None);
        }
    }
    Ok(())
}

/// Before every shop door, the Accelerator's and the monument, and to the far end of the agency's back room. The doors are where the shops' scripts put them,
/// metres from the middle of the house, to the right for whoever comes out.
fn places_to_go(closed: u8) -> Vec<(&'static str, Vec2)> {
    let pets = if closed < 5 { 0.9 } else { 4.6 };
    // while the bank closes there is a rope across its door, with a sign that says NO
    let step = |name: &str| if name == "the bank" && closed == 4 { 6.9 } else { 7.5 };
    let north = [("the cafe", -0.2), ("the bookshop", -2.3), ("the bakery", 3.4), ("the bank", 0.0)];
    let south = [("the agency", -1.4), ("the gym", 3.4), ("the laundry", -3.7), ("the pet shop", pets)];
    let house = |i: usize| -44.0 - 16.0 * i as f32;
    let back = Vec2::new(-40.5, 115.6);
    let mut out = vec![("the back room", back), ("the square", Vec2::new(-104.0, row::MIDDLE)), ("the Accelerator", Vec2::new(-115.1, row::MIDDLE))];
    out.extend(north.iter().enumerate().map(|(i, &(name, x))| (name, Vec2::new(house(i) - x, row::MIDDLE - step(name)))));
    out.extend(south.iter().enumerate().map(|(i, &(name, x))| (name, Vec2::new(house(i) + x, row::MIDDLE + step(name)))));
    out
}

#[test]
fn every_door_can_be_walked_to_and_back() {
    let mut faults = BTreeMap::new();
    for (closed, street) in (0..).zip(streets()) {
        let mut robot = Player::at(Vec3::new(HOME.x, 0.0, HOME.y), 0.0, 0.0);
        for (name, to) in places_to_go(closed).into_iter().chain([("home", HOME)]) {
            let walked = match street.free.way(flat(robot.feet), to) {
                Some(way) => follow(&mut robot, &way, closed).map_err(|p| format!("stuck at {p} by {}", name_at(p, closed))),
                None => Err(format!("no way to {to}, by {}", name_at(to, closed))),
            };
            if let Err(why) = walked {
                faults.insert(format!("{name}, {closed} rounds closed"), why);
                // go on from where it wanted to be
                robot.feet = Vec3::new(HOME.x, 0.0, HOME.y);
            }
        }
    }
    none_of(faults);
}

#[test]
fn the_robots_map_agrees_with_the_games_walls() {
    let mut dice = Dice(5);
    for (closed, street) in (0..).zip(streets()) {
        for _ in 0..4000 {
            let i = dice.below(street.free.yes.len());
            let p = street.free.at(i);
            let free = room::within(p, RADIUS) && !room::blocked(p, 0.0, RADIUS, deeds(closed));
            assert_eq!(street.free.yes[i], free, "at {p} with {closed} rounds closed");
        }
    }
}

#[test]
fn whoever_runs_about_and_jumps_can_always_walk_home() {
    let mut faults = BTreeMap::new();
    let mut dice = Dice(2026);
    for (closed, street) in (0..).zip(streets()) {
        let starts: Vec<usize> = (0..street.reached.yes.len()).filter(|&i| street.reached.yes[i] && street.reached.at(i).x < -20.0).collect();
        let known = street.reached.grown(GRID);
        for _ in 0..80 {
            let from = street.reached.at(starts[dice.below(starts.len())]);
            let mut robot = Player::at(Vec3::new(from.x, 0.0, from.y), 0.0, 0.0);
            let dt = [1.0 / 60.0, 1.0 / 30.0, 0.05][dice.below(3)];
            let (mut sprint, mut left) = (true, 0.0);
            for _ in 0..300 {
                if left <= 0.0 {
                    (robot.yaw, sprint, left) = (dice.roll() * TAU, dice.roll() < 0.7, 0.2 + 1.5 * dice.roll());
                }
                left -= dt;
                robot.walk(dt, Vec2::new(dice.roll() - 0.5, 1.0), sprint, dice.roll() < 0.2, deeds(closed), |_, _| None);
                let p = flat(robot.feet);
                if p.cmplt(LO + 1.0).any() || p.cmpgt(HI - 1.0).any() {
                    break; // it is home, on the lawns where the map ends
                }
                if room::blocked(p, robot.feet.y, RADIUS, deeds(closed)) {
                    let what = name_at(p, closed);
                    faults.entry(format!("jumped into {what}")).or_insert(format!("at {}, {closed} rounds closed", robot.feet));
                    break;
                }
                if !room::within(p, RADIUS) || robot.feet.y < 0.0 {
                    faults.insert(format!("left the world at {}", robot.feet), format!("{closed} rounds closed"));
                    break;
                }
                if robot.grounded() && !known.has(p) {
                    faults.entry(format!("no way home from {}", p.round())).or_insert(format!("{closed} rounds closed, by {}", name_at(p, closed)));
                    break;
                }
            }
        }
    }
    none_of(faults);
}

// ------------------------------------------------------------------ who else is about

/// The ground under a passer: points all over it. People are half a metre wide, machines as their cards say.
fn footprint(who: row::Passer, card: Option<&library::Card>) -> Vec<Vec2> {
    let (lo, hi) = card.map_or((Vec2::splat(-0.25), Vec2::splat(0.25)), |c| (Vec2::new(c.lo[0], c.lo[2]), Vec2::new(c.hi[0], c.hi[2])));
    let turn = Quat::from_rotation_y(who.yaw);
    let part = |i: usize| Vec2::new((i % 5) as f32, (i / 5) as f32) / 4.0;
    (0..25).map(|i| lo + (hi - lo) * part(i)).map(|p| flat(who.pos + turn * Vec3::new(p.x, 0.0, p.y))).collect()
}

#[test]
fn whoever_is_about_walks_round_things() {
    let mut faults = BTreeMap::new();
    for (closed, street) in (0..).zip(streets()) {
        for tick in 0..1500 {
            let t = tick as f32 * 0.2;
            let machines: Vec<_> = (0..row::FLEET.len()).filter_map(|i| Some((row::FLEET[i], footprint(row::machine(i, t, deeds(closed))?, library::card(row::FLEET[i]))))).collect();
            // those who have a place in a shop stand behind its glass or at its things: only who walks counts
            let strolls = |i: usize| row::person(i, t, deeds(closed)).filter(|p| p.pos != row::person(i, t + 1.0, deeds(closed)).unwrap().pos);
            let people: Vec<_> = (0..row::people_count()).filter_map(|i| Some(("a stroller", footprint(strolls(i)?, None)))).collect();
            for (who, feet) in machines.iter().chain(&people) {
                let hit = |p: &&Vec2| street.blocks.iter().any(|b| p.cmpgt(flat(b.lo)).all() && p.cmplt(flat(b.hi)).all());
                if let Some(p) = feet.iter().find(hit) {
                    faults.entry(format!("{who} goes through {}", name_at(*p, closed))).or_insert(format!("at {p}, {closed} rounds closed, after {t} s"));
                }
            }
            for (what, wheels) in &machines {
                for (_, feet) in &people {
                    if let Some(p) = feet.iter().find(|p| wheels.iter().any(|q| p.distance(*q) < 0.1)) {
                        faults.entry(format!("a stroller goes through {what}")).or_insert(format!("at {p}, {closed} rounds closed, after {t} s"));
                    }
                }
            }
        }
    }
    none_of(faults);
}

// ------------------------------------------------------------------ what is seen, and what is solid

/// Where a model has something between two heights, on a fine grid in its own directions.
fn seen(file: &'static str, low: f32, high: f32) -> Vec<Vec2> {
    let mut out: Vec<(i32, i32)> = Vec::new();
    for [a, b, c] in triangles(file) {
        let (lo, hi) = (a.y.min(b.y).min(c.y), a.y.max(b.y).max(c.y));
        if hi < low || lo > high {
            continue;
        }
        // points all over it, closer together than the grid
        let (u, v) = (b - a, c - a);
        let (nu, nv) = ((u.length() / FINE * 1.3).ceil().max(1.0), (v.length() / FINE * 1.3).ceil().max(1.0));
        for i in 0..=nu as i32 {
            for j in 0..=nv as i32 {
                let (s, t) = (i as f32 / nu, j as f32 / nv);
                let p = a + u * s + v * t;
                if s + t <= 1.001 && p.y >= low && p.y <= high {
                    let cell = ((p.x / FINE).round() as i32, (p.z / FINE).round() as i32);
                    if out.last() != Some(&cell) {
                        out.push(cell);
                    }
                }
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out.into_iter().map(|(x, z)| Vec2::new(x as f32, z as f32) * FINE).collect()
}

/// The triangles of a model file. What turns is everywhere it comes, other moving parts are at rest.
fn triangles(file: &str) -> Vec<[Vec3; 3]> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../game3d/assets").join(file);
    let gltf: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap_or_else(|_| panic!("{file} is not built"))).unwrap();
    let data = std::fs::read(path.with_extension("bin")).unwrap();
    let int = |v: &serde_json::Value| v.as_u64().unwrap_or(0) as usize;
    // where the numbers of an accessor begin, how many there are and how far apart
    let numbers = |i: usize, size: usize| {
        let (acc, view) = (&gltf["accessors"][i], &gltf["bufferViews"][int(&gltf["accessors"][i]["bufferView"])]);
        let apart = view["byteStride"].as_u64().map_or(size, |s| s as usize);
        (int(&view["byteOffset"]) + int(&acc["byteOffset"]), int(&acc["count"]), apart)
    };
    let float = |at: usize| f32::from_le_bytes(data[at..at + 4].try_into().unwrap());
    let list = |v: &serde_json::Value| -> Vec<f32> { v.as_array().map_or(Vec::new(), |a| a.iter().map(|x| x.as_f64().unwrap() as f32).collect()) };

    let nodes = gltf["nodes"].as_array().unwrap();
    let mut open: Vec<(usize, Mat4)> = gltf["scenes"][0]["nodes"].as_array().unwrap().iter().map(|n| (int(n), Mat4::IDENTITY)).collect();
    let mut out = Vec::new();
    while let Some((i, above)) = open.pop() {
        let n = &nodes[i];
        let or = |v: Vec<f32>, usual: Vec3| if v.is_empty() { usual } else { Vec3::from_slice(&v) };
        let turn = list(&n["rotation"]);
        let turn = if turn.is_empty() { Quat::IDENTITY } else { Quat::from_slice(&turn) };
        let place = above * Mat4::from_scale_rotation_translation(or(list(&n["scale"]), Vec3::ONE), turn, or(list(&n["translation"]), Vec3::ZERO));
        let turns = if n["name"].as_str().is_some_and(|name| name.starts_with("move_turn")) { 24 } else { 1 };
        for k in 0..turns {
            let place = place * Mat4::from_rotation_y(k as f32 * TAU / turns as f32);
            open.extend(n["children"].as_array().into_iter().flatten().map(|c| (int(c), place)));
        }
        let Some(mesh) = n["mesh"].as_u64() else { continue };
        for prim in gltf["meshes"][mesh as usize]["primitives"].as_array().unwrap() {
            let (at, count, apart) = numbers(int(&prim["attributes"]["POSITION"]), 12);
            let points: Vec<Vec3> = (0..count).map(|k| at + k * apart).map(|a| place.transform_point3(Vec3::new(float(a), float(a + 4), float(a + 8)))).collect();
            let long = gltf["accessors"][int(&prim["indices"])]["componentType"] == 5125;
            let size = if long { 4 } else { 2 };
            let (at, count, _) = numbers(int(&prim["indices"]), size);
            let corner = |k: usize| points[(0..size).rev().fold(0, |n, b| n << 8 | data[at + k * size + b] as usize)];
            out.extend((0..count / 3).map(|k| [corner(3 * k), corner(3 * k + 1), corner(3 * k + 2)]));
        }
    }
    out
}

/// One thing of the street: what of it is as high as a person's knees to eyes, and what of it is there at all
/// for somebody on foot. Places in the world.
struct Sight {
    at: Placed,
    when: When,
    body: Vec<Vec2>,
    any: Vec<Vec2>,
}

fn sights() -> &'static [Sight] {
    static SIGHTS: OnceLock<Vec<Sight>> = OnceLock::new();
    SIGHTS.get_or_init(|| {
        let mut models: BTreeMap<&'static str, (Vec<Vec2>, Vec<Vec2>)> = BTreeMap::new();
        let all = things();
        for (at, _) in &all {
            models.entry(at.file).or_insert_with(|| (seen(at.file, 0.35, 1.7), seen(at.file, 0.08, 2.2)));
        }
        let placed = |at: Placed, points: &[Vec2]| -> Vec<Vec2> {
            let turn = Quat::from_rotation_y(at.yaw);
            points.iter().map(|p| flat(at.pos + turn * Vec3::new(p.x, 0.0, p.y))).collect()
        };
        // what hangs on a wall high up is over everybody's head
        let low = all.into_iter().filter(|(at, _)| at.pos.y < 1.0);
        low.map(|(at, when)| Sight { at, when, body: placed(at, &models[at.file].0), any: placed(at, &models[at.file].1) }).collect()
    })
}

/// The corners of a cloud of points, in the model's own directions, for whoever has to mend it.
fn extent(at: Placed, points: &[Vec2]) -> String {
    let back = Quat::from_rotation_y(-at.yaw);
    let own = points.iter().map(|p| flat(back * (Vec3::new(p.x, 0.0, p.y) - at.pos.with_y(0.0))));
    let (lo, hi) = own.fold((Vec2::MAX, Vec2::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
    format!("{} places, x {:.2} to {:.2}, z {:.2} to {:.2} of the model at {}", points.len(), lo.x, hi.x, lo.y, hi.y, at.pos)
}

/// A house and its tenants are made for one another, and stand on the same spot.
fn same_house(a: Placed, b: Placed) -> bool {
    a.pos == b.pos && a.file.starts_with("models/row_") && b.file.starts_with("models/row_")
}

#[test]
fn nothing_stands_in_anything_else() {
    // neighbours may touch, and a few leaves may hang over (places of 5 x 5 cm)
    const TOUCH: f32 = 0.13;
    const LEAVES: usize = 12;
    let mut faults = BTreeMap::new();
    let all = sights();
    for (i, a) in all.iter().enumerate() {
        let solids = library::solids(a.at);
        for (k, b) in all.iter().enumerate() {
            if i == k || same_house(a.at, b.at) || !(0..=ROUNDS).any(|r| deeds(r).holds(a.when) && deeds(r).holds(b.when)) {
                continue;
            }
            let name = format!("{} stands in {}", b.at.file, a.at.file);
            let both = |(lo, hi): &(Vec3, Vec3), (from, to): &(Vec3, Vec3)| (hi.min(*to) - lo.max(*from)).cmpgt(Vec3::splat(TOUCH)).all();
            if library::solids(b.at).iter().any(|s| solids.iter().any(|t| both(s, t))) {
                faults.insert(name.clone(), format!("their solids meet, at {} and {}", b.at.pos, a.at.pos));
            }
            let deep = |p: &Vec2| solids.iter().any(|(lo, hi)| lo.y < BODY && p.cmpgt(flat(*lo) + TOUCH).all() && p.cmplt(flat(*hi) - TOUCH).all());
            let inside: Vec<Vec2> = b.body.iter().filter(|p| deep(p)).copied().collect();
            if inside.len() > LEAVES {
                faults.insert(name, extent(b.at, &inside));
            }
        }
    }
    none_of(faults);
}

#[test]
fn nobody_walks_through_what_they_see() {
    // how far a thing may stick out of its solid
    const TOLERANCE: f32 = 0.13;
    // machines that drive have no solids, and pigeons fly off
    let passes = |file: &str| row::FLEET.contains(&file) || file.ends_with("pigeons.gltf");
    let mut faults = BTreeMap::new();
    for (closed, street) in (0..).zip(streets()) {
        // where some body comes, less the tolerance
        let touched = street.reached.grown(RADIUS - TOLERANCE);
        for s in sights().iter().filter(|s| deeds(closed).holds(s.when) && !passes(s.at.file)) {
            let through: Vec<Vec2> = s.body.iter().filter(|p| touched.has(**p)).copied().collect();
            if !through.is_empty() {
                faults.insert(s.at.file.to_string(), format!("{}, {closed} rounds closed", extent(s.at, &through)));
            }
        }
    }
    none_of(faults);
}

#[test]
fn nobody_walks_into_what_they_do_not_see() {
    // how far from what is seen a solid may begin
    const TOLERANCE: f32 = 0.15;
    let mut faults = BTreeMap::new();
    for (closed, street) in (0..).zip(streets()) {
        let mut there = Map::new(FINE);
        for p in sights().iter().filter(|s| deeds(closed).holds(s.when)).flat_map(|s| &s.any) {
            if let Some(i) = there.index(*p) {
                there.yes[i] = true;
            }
        }
        let there = there.grown(TOLERANCE);
        let touched = street.reached.grown(RADIUS + GRID);
        for (at, _) in things().into_iter().filter(|(_, when)| deeds(closed).holds(*when)) {
            for (lo, hi) in library::solids(at).into_iter().filter(|(lo, _)| lo.y < BODY) {
                let (lo, size) = (flat(lo), flat(hi - lo));
                // round its edge; round things have square solids, so its very corners don't count
                let (nx, nz) = ((size.x / FINE).ceil() as i32, (size.y / FINE).ceil() as i32);
                let edge = |n: i32| (0..=n).map(move |k| k as f32 / n as f32).filter(move |s| s.min(1.0 - s) * n as f32 * FINE >= 0.15);
                let sides = edge(nx).flat_map(|s| [Vec2::new(s, 0.0), Vec2::new(s, 1.0)]).chain(edge(nz).flat_map(|s| [Vec2::new(0.0, s), Vec2::new(1.0, s)]));
                let bare: Vec<Vec2> = sides.map(|s| lo + size * s).filter(|p| touched.has(*p) && !there.has(*p)).collect();
                if !bare.is_empty() {
                    faults.insert(format!("{} {:.2} x {:.2}", at.file, size.x, size.y), format!("{}, {closed} rounds closed", extent(at, &bare)));
                }
            }
        }
    }
    none_of(faults);
}
