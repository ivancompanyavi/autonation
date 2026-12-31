//! Runway Row: the street of shops across the avenue from the campus's west gate. One can walk there. It is
//! scenery: the sim knows nothing of it, but it watches the company: every round that closes takes shops from
//! people and gives them to machines, on the pavements too.
//!
//! The street runs west from the avenue, 16 m wide between two rows of four houses, to a square with the
//! Accelerator at its end. All its models come from the library, whose cards say what is solid.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Vec2, Vec3};

use crate::library;
use crate::models::Placed;
use crate::cast;
use crate::people::{self, Carry, Figure, STRIDE, standing, walking};
use crate::room::{self, Deeds, When};

/// It is only there natively: its models would fill a phone's memory, and the web build is a demo.
pub const OPEN: bool = cfg!(not(target_arch = "wasm32"));

/// The middle line of the street, and of the gate in the fence.
pub const MIDDLE: f32 = 92.0;
/// Half its width, from wall to middle.
const HALF: f32 = 8.0;
/// Where the houses begin (the avenue's west kerb), and the square, and the Accelerator.
const EAST: f32 = -36.0;
const SQUARE: f32 = -100.0;
const END: f32 = -116.0;
/// Half the length of the square, north to south.
const SQUARE_HALF: f32 = 20.0;
/// The middle of the avenue.
const AVENUE: f32 = -28.0;
/// Rounds the company can close.
pub const ROUNDS: u8 = 5;

/// From this many closed rounds to that many.
const fn during(from: u8, to: u8) -> When {
    When::Rounds(from, to)
}
const fn from(round: u8) -> When {
    When::Rounds(round, u8::MAX)
}
const fn until(round: u8) -> When {
    When::Rounds(0, round - 1)
}

/// A house, with the three tenants of its ground floor and when each is there.
struct House {
    files: [&'static str; 4],
    tenants: [When; 3],
}

macro_rules! house {
    // the second tenant and the third come with a round
    ($name:literal, $closing:expr, $ai:expr) => {
        house!($name, [until($closing), during($closing, $ai - 1), from($ai)])
    };
    // or, in a shop with a job for us, when it is taken and when it is handed over
    ($name:literal) => {
        house!($name, [When::Tenant($name, 0), When::Tenant($name, 1), When::Tenant($name, 2)])
    };
    ($name:literal, $tenants:expr) => {
        House {
            files: [
                concat!("models/row_", $name, ".gltf"),
                concat!("models/row_", $name, "_people.gltf"),
                concat!("models/row_", $name, "_closing.gltf"),
                concat!("models/row_", $name, "_ai.gltf"),
            ],
            tenants: $tenants,
        }
    };
}

/// Both sides of the street, from the avenue to the square.
const NORTH: [House; 4] = [house!("cafe", 2, 3), house!("books", 1, 2), house!("bakery", 3, 4), house!("bank", 4, 5)];
const SOUTH: [House; 4] = [house!("agency"), house!("gym", 1, 2), house!("laundry", 2, 3), house!("pets", 4, 5)];

/// What hangs across the street on its middle line.
const BANNERS: [&str; 6] = [
    "models/row_banner_0.gltf",
    "models/row_banner_1.gltf",
    "models/row_banner_2.gltf",
    "models/row_banner_3.gltf",
    "models/row_banner_4.gltf",
    "models/row_banner_5.gltf",
];
const BOARDS: [&str; 6] = [
    "models/row_accelerator_0.gltf",
    "models/row_accelerator_1.gltf",
    "models/row_accelerator_2.gltf",
    "models/row_accelerator_3.gltf",
    "models/row_accelerator_4.gltf",
    "models/row_accelerator_5.gltf",
];

/// The way a front looks.
const TO_NORTH: f32 = 0.0;
const TO_SOUTH: f32 = PI;
const TO_WEST: f32 = FRAC_PI_2;
const TO_EAST: f32 = -FRAC_PI_2;

/// The two lines of furniture, between the shops' own things and the cobbles.
const N: f32 = 87.6;
const S: f32 = 96.4;

/// Everything loose: file, where (x, height, z), which way it looks, when.
const THINGS: &[(&str, [f32; 3], f32, When)] = &[
    // north side
    ("models/street_sign_post.gltf", [-39.5, 0.0, N], 0.3, When::Always),
    ("models/street_lamp.gltf", [-44.0, 0.0, N], TO_SOUTH, When::Always),
    ("models/street_bench.gltf", [-48.0, 0.0, N], TO_SOUTH, When::Always),
    ("models/street_tree_grate.gltf", [-52.0, 0.0, N], TO_SOUTH, When::Always),
    ("models/street_bike_rack.gltf", [-56.0, 0.0, N], TO_SOUTH, until(3)),
    ("models/street_scooters.gltf", [-56.0, 0.0, N], TO_SOUTH, from(3)),
    ("models/street_bin.gltf", [-59.0, 0.0, N], TO_SOUTH, When::Always),
    ("models/street_lamp.gltf", [-60.5, 0.0, N], TO_SOUTH, When::Always),
    ("models/street_planter.gltf", [-64.0, 0.0, N], TO_SOUTH, When::Always),
    ("models/street_tree_grate.gltf", [-68.0, 0.0, N], TO_SOUTH, When::Always),
    ("models/street_postbox.gltf", [-71.0, 0.0, N], TO_SOUTH, When::Always),
    ("models/street_lamp.gltf", [-76.5, 0.0, N], TO_SOUTH, When::Always),
    ("models/street_bench.gltf", [-80.0, 0.0, N], TO_SOUTH, When::Always),
    ("models/street_tree_grate.gltf", [-84.0, 0.0, N], TO_SOUTH, When::Always),
    ("models/street_planter.gltf", [-88.0, 0.0, N], TO_SOUTH, When::Always),
    ("models/street_lamp.gltf", [-92.5, 0.0, N], TO_SOUTH, When::Always),
    ("models/street_hydrant.gltf", [-97.0, 0.0, N], TO_SOUTH, When::Always),
    // south side
    ("models/street_newsstand.gltf", [-41.5, 0.0, S], TO_NORTH, until(3)),
    ("models/street_charger.gltf", [-41.5, 0.0, S], TO_NORTH, from(3)),
    ("models/street_bin.gltf", [-45.0, 0.0, S], TO_NORTH, When::Always),
    ("models/street_planter.gltf", [-48.0, 0.0, S], TO_NORTH, When::Always),
    ("models/street_tree_grate.gltf", [-52.0, 0.0, S], TO_NORTH, When::Always),
    ("models/street_bench.gltf", [-56.0, 0.0, S], TO_NORTH, When::Always),
    ("models/poster_column.gltf", [-61.0, 0.0, S], TO_NORTH, When::Always),
    ("models/street_planter.gltf", [-65.0, 0.0, S], TO_NORTH, When::Always),
    ("models/street_tree_grate.gltf", [-68.0, 0.0, S], TO_NORTH, When::Always),
    ("models/vehicle_cargo_bike.gltf", [-72.5, 0.0, S], TO_WEST, until(2)),
    ("models/bot_leaflets.gltf", [-72.5, 0.0, S], TO_NORTH, from(2)),
    ("models/street_bench.gltf", [-79.0, 0.0, S], TO_NORTH, When::Always),
    ("models/street_tree_grate.gltf", [-84.0, 0.0, S], TO_NORTH, When::Always),
    ("models/street_charger.gltf", [-88.0, 0.0, S], TO_NORTH, from(2)),
    ("models/street_bin.gltf", [-94.0, 0.0, S], TO_NORTH, When::Always),
    // the square: the monument, and what is sold round it
    ("models/square_unicorn.gltf", [-108.0, 0.0, MIDDLE], TO_EAST, When::Always),
    ("models/square_stage.gltf", [-109.0, 0.0, 109.0], TO_NORTH, When::Always),
    ("models/vehicle_taco_truck.gltf", [-102.0, 0.0, 79.0], 0.0, until(3)),
    ("models/vehicle_taco_truck_ai.gltf", [-102.0, 0.0, 79.0], 0.0, from(3)),
    ("models/bot_queue.gltf", [-106.6, 0.0, 80.0], TO_NORTH, from(4)),
    ("models/square_stall_people.gltf", [-107.0, 0.0, 74.3], TO_SOUTH, until(2)),
    ("models/square_stall_ai.gltf", [-107.0, 0.0, 74.3], TO_SOUTH, from(2)),
    ("models/square_chess.gltf", [-103.0, 0.0, 105.5], TO_NORTH, from(1)),
    ("models/square_billboard.gltf", [-102.2, 0.0, 101.4], TO_WEST, from(2)),
    ("models/street_cafe_set.gltf", [-103.0, 0.0, 105.5], TO_NORTH, until(1)),
    ("models/street_bench.gltf", [-112.6, 0.0, 101.5], TO_EAST, When::Always),
    ("models/street_bench.gltf", [-112.6, 0.0, 83.0], TO_EAST, When::Always),
    ("models/street_lamp.gltf", [-113.0, 0.0, 86.0], TO_EAST, When::Always),
    ("models/street_lamp.gltf", [-113.0, 0.0, 98.0], TO_EAST, When::Always),
    ("models/pigeons.gltf", [-105.0, 0.0, 87.0], 0.0, until(4)),
    // machines that drive themselves park where they like, but not in the lane of the others
    ("models/vehicle_van.gltf", [-107.4, 0.0, 99.0], TO_WEST, during(1, 2)),
    ("models/vehicle_robotaxi.gltf", [-107.4, 0.0, 98.8], TO_WEST, from(3)),
    // on the bare walls that look at the square
    ("models/poster_wall.gltf", [-100.0, 0.7, 72.9], TO_WEST, When::Always),
    ("models/poster_wall.gltf", [-100.0, 0.7, 111.0], TO_WEST, When::Always),
    ("models/wall_neon_agi.gltf", [-100.0, 3.6, 106.5], TO_WEST, from(3)),
    ("models/bot_window_cleaner.gltf", [-100.0, 5.6, 81.0], TO_WEST, from(2)),
    ("models/wall_ac.gltf", [-100.0, 4.2, 103.5], TO_WEST, When::Always),
    ("models/wall_dish.gltf", [-100.0, 6.4, 103.4], TO_WEST, When::Always),
];

/// All of the street that stands still, and when it is there.
pub fn pieces() -> Vec<(Placed, When)> {
    let mut out = Vec::new();
    if !OPEN {
        return out;
    }
    let mut put = |file: &'static str, x: f32, y: f32, z: f32, yaw: f32, when: When| out.push((Placed { file, pos: Vec3::new(x, y, z), yaw }, when));
    put("models/row_crossing.gltf", AVENUE, 0.0, MIDDLE, FRAC_PI_2, When::Always);
    put("models/row_arch.gltf", EAST - 1.0, 0.0, MIDDLE, 0.0, When::Always);
    for (side, yaw, houses) in [(-1.0, TO_SOUTH, &NORTH), (1.0, TO_NORTH, &SOUTH)] {
        for (i, h) in houses.iter().enumerate() {
            let (x, z) = (EAST - 16.0 * (i as f32 + 0.5), MIDDLE + side * HALF);
            put(h.files[0], x, 0.0, z, yaw, When::Always);
            for (file, when) in h.files[1..].iter().zip(h.tenants) {
                put(file, x, 0.0, z, yaw, when);
            }
        }
        // the square's two ends
        for k in 0..2 {
            put("models/row_garden_wall.gltf", END + 4.0 + 8.0 * k as f32, 0.0, MIDDLE + side * SQUARE_HALF, yaw, When::Always);
        }
    }
    put("models/row_agency_back.gltf", AGENCY.x, 0.0, AGENCY.z, TO_NORTH, When::Always);
    put("models/row_agency_ceiling.gltf", AGENCY.x, 0.0, AGENCY.z, TO_NORTH, When::Always);
    for i in 0..4 {
        put("models/row_paving.gltf", EAST - 16.0 * (i as f32 + 0.5), 0.0, MIDDLE, 0.0, When::Always);
    }
    put("models/row_square.gltf", (SQUARE + END) / 2.0, 0.0, MIDDLE, 0.0, When::Always);
    put("models/row_accelerator.gltf", END, 0.0, MIDDLE, TO_EAST, When::Always);
    put("models/row_accelerator_humans.gltf", END, 0.0, MIDDLE, TO_EAST, until(3));
    put("models/row_accelerator_robots.gltf", END, 0.0, MIDDLE, TO_EAST, from(3));
    for r in 0..=ROUNDS {
        let now = if r == ROUNDS { from(r) } else { during(r, r) };
        put(BOARDS[r as usize], END, 0.0, MIDDLE, TO_EAST, now);
        put(BANNERS[r as usize], -45.0, 0.0, MIDDLE, 0.0, now);
    }
    for x in [-57.0, -73.0, -89.0] {
        put("models/row_string_lights.gltf", x, 0.0, MIDDLE, 0.0, When::Always);
    }
    for x in [-65.0, -81.0] {
        put("models/row_bunting.gltf", x, 0.0, MIDDLE, 0.0, until(3));
    }
    for &(file, [x, y, z], yaw, when) in THINGS {
        put(file, x, y, z, yaw, when);
    }
    out
}

/// The back room of a shop that hires the company: the sim's cells are in it (`place.rs`), and one gets there
/// through the shop. The room itself is a model like the houses.
pub struct BackRoom {
    /// the shop, by its id in the sim's `JOBS`
    pub job: &'static str,
    /// its inner corners: the floor at the north-west, the ceiling at the south-east
    pub lo: Vec3,
    pub hi: Vec3,
    /// where its lamps hang, and those of the shop one comes through
    pub lamps: [Vec3; 6],
    pub shop_lamps: [Vec3; 2],
    /// its door, shut until the job is taken and standing open after that, and where that goes
    pub door: [&'static str; 2],
    pub at: Vec3,
    /// what the shut door closes
    pub way: (Vec3, Vec3),
    /// just inside the door, looking at the room
    pub inside: Vec3,
    /// where its meter hangs: the wall across from the door, looking at whoever comes in
    pub meter: Vec3,
}

const AGENCY: Vec3 = Vec3::new(EAST - 8.0, 0.0, MIDDLE + HALF);

pub const BACK_ROOMS: [BackRoom; 1] = [BackRoom {
    job: "agency",
    lo: Vec3::new(AGENCY.x - 7.4, 0.0, AGENCY.z + 3.65),
    hi: Vec3::new(AGENCY.x + 7.4, 4.1, AGENCY.z + 16.4),
    lamps: [
        Vec3::new(AGENCY.x - 4.8, 3.35, AGENCY.z + 6.9),
        Vec3::new(AGENCY.x, 3.35, AGENCY.z + 6.9),
        Vec3::new(AGENCY.x + 4.8, 3.35, AGENCY.z + 6.9),
        Vec3::new(AGENCY.x - 4.8, 3.35, AGENCY.z + 13.1),
        Vec3::new(AGENCY.x, 3.35, AGENCY.z + 13.1),
        Vec3::new(AGENCY.x + 4.8, 3.35, AGENCY.z + 13.1),
    ],
    shop_lamps: [Vec3::new(AGENCY.x - 3.4, 3.15, AGENCY.z + 1.7), Vec3::new(AGENCY.x + 3.4, 3.15, AGENCY.z + 1.7)],
    door: ["models/row_agency_door.gltf", "models/row_agency_door_open.gltf"],
    at: AGENCY,
    way: (Vec3::new(AGENCY.x - 2.0, 0.0, AGENCY.z + 3.5), Vec3::new(AGENCY.x - 0.8, 2.4, AGENCY.z + 3.7)),
    inside: Vec3::new(AGENCY.x - 1.4, 0.0, AGENCY.z + 4.6),
    meter: Vec3::new(AGENCY.x - 4.3, 1.95, AGENCY.z + 16.35),
}];

/// What is over the heads of whoever is in a back room: left out of the view from above, which looks into it.
pub fn is_roof(file: &str) -> bool {
    matches!(file, "models/row_agency.gltf" | "models/row_agency_ceiling.gltf")
}

/// Where the street's trees stand (in their iron guards).
pub fn trees() -> Vec<Vec2> {
    THINGS.iter().filter(|t| OPEN && t.0.ends_with("tree_grate.gltf")).map(|t| Vec2::new(t.1[0], t.1[2])).collect()
}

/// The ground outside the fence that can be walked on: corners on the plan. Walls and fences on it are solid
/// by themselves; its edges stop whoever finds a gap between them.
pub fn grounds() -> [(Vec2, Vec2); 4] {
    [
        // from inside the gate to between the houses
        (Vec2::new(EAST - 1.0, MIDDLE - 9.0), Vec2::new(-18.0, MIDDLE + 9.0)),
        (Vec2::new(SQUARE - 1.0, MIDDLE - HALF), Vec2::new(EAST, MIDDLE + HALF)),
        (Vec2::new(END, MIDDLE - SQUARE_HALF), Vec2::new(SQUARE, MIDDLE + SQUARE_HALF)),
        // through the agency to its back room
        (Vec2::new(AGENCY.x - 8.0, AGENCY.z - 1.0), Vec2::new(AGENCY.x + 8.0, AGENCY.z + 18.0)),
    ]
}

/// Is this on the block's land (where the town would otherwise put a park)?
pub fn takes(p: Vec2) -> bool {
    OPEN && p.x > END - 20.0 && p.x < EAST && (p.y - MIDDLE).abs() < SQUARE_HALF + 8.0
}

// ------------------------------------------------------------------ who is about

/// Somebody or something on the move.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Passer {
    pub pos: Vec3,
    pub yaw: f32,
    /// how a person holds themselves; machines have none
    pub figure: Option<Figure>,
}

/// A round trip along the street: down one side, up the other, with a wide turn at each end.
struct Loop {
    /// half the distance between the way there and the way back
    apart: f32,
    west: f32,
    east: f32,
}

/// People keep to the cobbles between the furniture and the lane, machines to the lane; they turn before the
/// people do, so that nobody is run over.
const PEOPLE: Loop = Loop { apart: 2.75, west: -98.0, east: -42.0 };
const MACHINES: Loop = Loop { apart: 1.0, west: -97.0, east: -43.0 };

impl Loop {
    fn length(&self) -> f32 {
        2.0 * (self.east - self.west) + TAU * self.apart
    }

    /// The point `d` metres along, and the yaw of whoever walks there.
    fn at(&self, d: f32) -> (Vec2, f32) {
        let (long, bend) = (self.east - self.west, PI * self.apart);
        let d = d.rem_euclid(self.length());
        // west along the north side, round, east along the south side, round
        let (back, d) = if d < long + bend { (1.0, d) } else { (-1.0, d - long - bend) };
        let (start, end) = if back > 0.0 { (self.east, self.west) } else { (self.west, self.east) };
        if d < long {
            return (Vec2::new(start - back * d, MIDDLE - back * self.apart), back * FRAC_PI_2);
        }
        let a = (d - long) / self.apart;
        (Vec2::new(end - back * self.apart * a.sin(), MIDDLE - back * self.apart * a.cos()), back * FRAC_PI_2 + a)
    }
}

/// People walking in the street with so many rounds closed.
const STROLLERS: [usize; 6] = [8, 7, 5, 3, 2, 1];
/// Machines in the lane: how many of `FLEET` are out.
const OUT: [usize; 6] = [0, 1, 3, 4, 5, 6];
/// The machines, in the order they come.
pub const FLEET: [&str; 6] = [
    "models/bot_courier.gltf",
    "models/bot_cleaner.gltf",
    "models/bot_walker.gltf",
    "models/bot_courier.gltf",
    "models/bot_guard.gltf",
    "models/bot_walker.gltf",
];
/// Metres a second: slower than anybody who has somewhere to be.
const FLEET_SPEED: f32 = 1.1;
pub const DRONES: usize = 3;
pub const DRONE: &str = "models/drone_parcel.gltf";

/// Someone who has a place in a shop or stall, or at its door: where, which way they look, and when.
struct Staff {
    /// the model whose card gives them their place, and which of its people they are
    spot: (&'static str, usize),
    pos: Vec3,
    yaw: f32,
    when: When,
}

/// Where to stand to talk to Mr Hire, at the door of the agency.
pub const BEFORE_MR_HIRE: Vec3 = Vec3::new(-44.4, 0.0, 97.1);

/// People with a place of their own, that no model's card gives them: who, where (x, z), which way, when.
const POSTED: &[(&str, [f32; 2], f32, When)] = &[
    // beside the agency's door, whoever the tenant is
    ("mr-hire", [-44.2, 99.1], TO_NORTH, When::Always),
    // whoever still has an order with us when their shop is gone
    ("bookseller", [-62.2, 86.4], TO_SOUTH, When::Client("dog-eared-books", 2)),
    ("trainer", [-58.6, 97.8], TO_NORTH, When::Client("sweat-equity", 2)),
    ("cafe-owner", [-46.2, 86.4], TO_SOUTH, When::Client("daily-grind", 3)),
    ("launderer", [-75.4, 97.8], TO_NORTH, When::Client("suds-and-duds", 3)),
    ("baker", [-74.0, 86.4], TO_SOUTH, When::Client("grandmas-crumbs", 4)),
    ("teller", [-90.2, 86.4], TO_SOUTH, When::Client("first-savings", 5)),
    ("pet-keeper", [-90.5, 97.8], TO_NORTH, When::Client("paws-for-thought", 5)),
    // in front of the Accelerator
    ("partner", [-113.6, 89.4], TO_EAST, from(3)),
    ("rival", [-104.6, 88.6], TO_EAST, When::Client("promptheus", 5)),
];

fn staff() -> &'static [Staff] {
    static STAFF: std::sync::OnceLock<Vec<Staff>> = std::sync::OnceLock::new();
    STAFF.get_or_init(|| {
        let carded = pieces().into_iter().flat_map(|(at, when)| {
            let name = at.file.trim_start_matches("models/").trim_end_matches(".gltf");
            library::people(at).into_iter().enumerate().map(move |(n, (pos, yaw))| Staff { spot: (name, n), pos, yaw, when })
        });
        let posted = POSTED.iter().map(|&(who, [x, z], yaw, when)| Staff { spot: (who, 0), pos: Vec3::new(x, 0.0, z), yaw, when });
        carded.chain(posted).collect()
    })
}

/// Which place somebody of the street has: what `cast` knows them by. Who walks about has "stroller" and a number.
pub fn spot(i: usize) -> (&'static str, usize) {
    i.checked_sub(STROLLERS[0]).map_or(("stroller", i), |k| staff()[k].spot)
}

/// How many people the street ever has, and the model of each.
pub fn people_count() -> usize {
    if OPEN { STROLLERS[0] + staff().len() } else { 0 }
}

pub fn person_file(i: usize) -> &'static str {
    cast::at(spot(i)).look
}

fn stage(deeds: Deeds) -> usize {
    deeds.closed().min(ROUNDS) as usize
}

/// Metres that stroller `i` has gone, `t` seconds after setting off.
fn strolled(i: usize, t: f32) -> f32 {
    t * people::STROLL + i as f32 * PEOPLE.length() / STROLLERS[0] as f32 + 2.0 * (i % 3) as f32
}

fn driven(i: usize, t: f32) -> f32 {
    t * FLEET_SPEED + i as f32 * MACHINES.length() / FLEET.len() as f32
}

/// How many metres stroller `j` is ahead of stroller `i`, each with their own time on the way.
pub fn strollers_apart((i, t): (usize, f32), (j, u): (usize, f32)) -> f32 {
    (strolled(j, u) - strolled(i, t)).rem_euclid(PEOPLE.length())
}

/// The same for two machines.
pub fn machines_apart((i, t): (usize, f32), (j, u): (usize, f32)) -> f32 {
    (driven(j, u) - driven(i, t)).rem_euclid(MACHINES.length())
}

/// Does this one walk about?
pub fn strolls(i: usize) -> bool {
    i < STROLLERS[0]
}

/// Where person `i` of the street is, `t` seconds into the game, and which way they look; nowhere, when
/// machines have taken their place.
pub fn place(i: usize, t: f32, deeds: Deeds) -> Option<(Vec3, f32)> {
    if strolls(i) {
        let (at, yaw) = PEOPLE.at(strolled(i, t));
        return (i < STROLLERS[stage(deeds)]).then_some((Vec3::new(at.x, 0.0, at.y), yaw));
    }
    staff().get(i - STROLLERS[0]).filter(|s| deeds.holds(s.when)).map(|s| (s.pos, s.yaw))
}

/// How person `i` holds themselves: `t` is their time on the way, `clock` what the rest of them goes by, and
/// `pace` is 1 at a walk and 0 when they stand.
pub fn figure(i: usize, t: f32, clock: f32, pace: f32) -> Figure {
    let clock = clock + i as f32 * 5.3;
    if !strolls(i) {
        return standing(clock, Carry::Nothing);
    }
    let carry = [Carry::Nothing, Carry::Mug, Carry::Nothing, Carry::Laptop][i % 4];
    let walk = walking(strolled(i, t) / STRIDE, clock, carry);
    if pace >= 1.0 { walk } else { standing(clock, carry).blend(&walk, pace) }
}

/// Person `i` of the street when nothing holds them up (`crowd` knows what does).
pub fn person(i: usize, t: f32, deeds: Deeds) -> Option<Passer> {
    place(i, t, deeds).map(|(pos, yaw)| Passer { pos, yaw, figure: Some(figure(i, t, t, 1.0)) })
}

/// Machine `i` of `FLEET`.
pub fn machine(i: usize, t: f32, deeds: Deeds) -> Option<Passer> {
    (i < OUT[stage(deeds)]).then(|| {
        let (at, yaw) = MACHINES.at(driven(i, t));
        Passer { pos: Vec3::new(at.x, 0.0, at.y), yaw, figure: None }
    })
}

/// Drone `i`, over the roofs' edge and the banners: they come with the third round.
pub fn drone(i: usize, t: f32, deeds: Deeds) -> Option<Passer> {
    (deeds.closed() >= 2 && i < DRONES).then(|| {
        let way = Loop { apart: 4.5, west: -108.0, east: -34.0 };
        let (at, yaw) = way.at(t * 4.5 + i as f32 * way.length() / DRONES as f32 * 0.8);
        Passer { pos: Vec3::new(at.x, 9.5 + i as f32 + 0.3 * (t * 0.9 + i as f32).sin(), at.y), yaw, figure: None }
    })
}

/// Farther from the street than this (metres), nobody sees who is about: they need not be drawn.
const SEEN: f32 = 60.0;

pub fn in_sight(eye: Vec3) -> bool {
    let (lo, hi) = (Vec2::new(END, MIDDLE - SQUARE_HALF), Vec2::new(-20.0, MIDDLE + SQUARE_HALF));
    let p = Vec2::new(eye.x, eye.z);
    OPEN && p.clamp(lo, hi).distance(p) < SEEN
}

/// Is this one of the street's details: a shop's inside, furniture, what hangs over it? From most of the campus
/// the houses hide them all.
pub fn is_detail(file: &str) -> bool {
    let bones = ["row_paving", "row_square", "row_crossing", "row_arch", "row_garden_wall", "yard_fence_gate", "campus_lobby", "campus_lobby_roof"];
    let name = file.trim_start_matches("models/").trim_end_matches(".gltf");
    let house = NORTH.iter().chain(&SOUTH).any(|h| h.files[0] == file) || name == "row_accelerator";
    library::card(file).is_some() && !house && !bones.contains(&name)
}

/// Can the details be seen from here? From near by, or from farther away when looking straight down the street.
pub fn details_show(eye: Vec3) -> bool {
    in_sight(eye) || OPEN && (eye.z - MIDDLE).abs() < 30.0 && eye.x < 120.0 && !room::indoors(eye)
}

/// The files of who is about.
pub fn model_files() -> Vec<&'static str> {
    if OPEN { FLEET.into_iter().chain([DRONE]).collect() } else { Vec::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_details_are_hidden_from_the_garage_but_not_from_the_gate() {
        assert!(!details_show(Vec3::new(40.0, 1.7, 20.0)));
        assert!(details_show(Vec3::new(-8.0, 1.7, 90.0)) && details_show(Vec3::new(60.0, 1.7, 92.0)));
        assert!(is_detail("models/row_cafe_people.gltf") && is_detail("models/street_bench.gltf"));
        assert!(!is_detail("models/row_cafe.gltf") && !is_detail("models/yard_tree.gltf"));
    }

    #[test]
    fn every_round_leaves_fewer_people_and_more_machines() {
        for closed in 0..ROUNDS {
            let people = |c: u8| (0..people_count()).filter(|&i| person(i, 10.0, Deeds::ALL.after(c)).is_some()).count();
            let machines = |c: u8| (0..FLEET.len()).filter(|&i| machine(i, 10.0, Deeds::ALL.after(c)).is_some()).count();
            assert!(people(closed + 1) < people(closed) && machines(closed + 1) > machines(closed), "after round {closed}");
        }
    }
}
