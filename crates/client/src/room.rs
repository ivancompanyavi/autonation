//! The campus as a place: the buildings around the sim's areas (Ivan, 2026-12-21: phases 1 and 3 of the
//! quality plan). Everything about them that is not a picture lives here: where each piece stands, where
//! the lamps hang, what the player bumps into and walks on, and what is shut until it is bought.
//!
//! Every building holds the cells of one area, with an aisle around them for walls and props. The office
//! hall has the second floor on top of it, with stairs up the hall's north wall; from there a glass bridge
//! leads to the annex. The data center is across the yard. It is client data: where anything may be built is
//! the sim's business (`autonation_sim::areas`), and nothing here is saved.

use std::f32::consts::{FRAC_PI_2, PI};
use std::ops::RangeInclusive;
use std::sync::OnceLock;

use autonation_sim::areas::{area, owns_area};
use autonation_sim::GameState;
use autonation_sim::clients::is_waiting;
use autonation_sim::config::{AREAS, AreaDef, GATES, JOBS, NAMED_CLIENTS, job};
use glam::{Vec2, Vec3};

use crate::cinema;
use crate::library;
use crate::lobby;
use crate::models::{CELL, Placed};
use crate::place::{level_at, LEVEL_HEIGHT, corner, floor_of};
use crate::row;

/// Length of one bay: a wall panel, from column to column.
pub const BAY: f32 = 8.0;
/// From the first row and column of cells to the inner face of the north and west walls. (The aisles along
/// the other two are `BAY - AISLE` wide.)
const AISLE: f32 = 4.6;
/// Underside of the roof, above the room's floor.
pub const ROOF: f32 = 14.3;
/// How far a wall reaches outwards from its inner face.
const WALL: f32 = 0.6;
/// How far a column stands into the room.
const POST: f32 = 0.45;
/// Clear width and height of a gate.
const GATE: f32 = 7.0;
pub const GATE_HEIGHT: f32 = 6.2;
/// Tall enough that nobody jumps it.
const OVERHEAD: f32 = 2.2;
/// Room for a body that stands under something.
const BODY: f32 = 1.8;

/// The stairs from the office hall to the second floor climb east along its north wall: from here...
const STAIRS_FOOT: f32 = 104.0;
/// ...to here, where the opening in the upper floor ends. One bay of that floor is open above them.
const STAIRS_TOP: f32 = 127.4;
const STAIRS_WIDTH: f32 = 2.4;
const STAIRWELL: f32 = 2.8;
/// The skybridge crosses to the annex through this bay of both walls (counted from the north).
const BRIDGE_BAY: i32 = 5;

/// Which areas the company owns, by their place in `AREAS`, and which shops it works for, by theirs in `JOBS`:
/// a building or a back room that is not ours is shut.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Deeds {
    areas: [bool; AREAS.len()],
    jobs: [bool; JOBS.len()],
    /// who is in the shops that hire us: people, people on their way out, or machines
    tenants: [u8; JOBS.len()],
    /// how many funding rounds have closed
    closed: u8,
    /// which clients have an order with us, or one to give (by their place in `NAMED_CLIENTS`)
    clients: [bool; NAMED_CLIENTS.len()],
}

impl Deeds {
    pub const ALL: Deeds = Deeds { areas: [true; AREAS.len()], jobs: [true; JOBS.len()], tenants: [0; JOBS.len()], closed: 0, clients: [false; NAMED_CLIENTS.len()] };

    pub fn of(state: &GameState) -> Deeds {
        Deeds {
            areas: std::array::from_fn(|i| owns_area(state, &AREAS[i])),
            jobs: std::array::from_fn(|i| state.jobs.iter().any(|j| j.id == JOBS[i].id)),
            tenants: std::array::from_fn(|i| state.jobs.iter().find(|j| j.id == JOBS[i].id).map_or(0, |j| 1 + j.signed as u8)),
            closed: rounds_closed(state),
            clients: std::array::from_fn(|i| is_waiting(state, &NAMED_CLIENTS[i])),
        }
    }

    /// The same company with so many rounds closed, if it takes every job as soon as it is offered and hands it
    /// over by the next round.
    pub fn after(self, closed: u8) -> Deeds {
        let tenants = std::array::from_fn(|i| (closed as u32 + 1).saturating_sub(JOBS[i].requires_milestone).min(2) as u8);
        Deeds { closed, tenants, ..self }
    }

    pub fn closed(&self) -> u8 {
        self.closed
    }

    pub fn holds(&self, when: When) -> bool {
        match when {
            When::Always => true,
            When::Owned(id) => self.ours(id),
            When::ForSale(id) => !self.ours(id),
            When::Rounds(from, to) => (from..=to).contains(&self.closed),
            When::Client(id, from) => self.closed >= from && NAMED_CLIENTS.iter().position(|c| c.id == id).is_some_and(|i| self.clients[i]),
            When::Tenant(id, n) => JOBS.iter().position(|j| j.id == id).is_some_and(|i| self.tenants[i] == n),
        }
    }

    fn ours(&self, id: &str) -> bool {
        match JOBS.iter().position(|j| j.id == id) {
            Some(i) => self.jobs[i],
            None => self.areas[index(id)],
        }
    }
}

/// When something is there: always, once an area is ours (or a job taken), or until then. Both go by their id.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum When {
    Always,
    Owned(&'static str),
    ForSale(&'static str),
    /// while so many funding rounds have closed: from the first number to the second
    Rounds(u8, u8),
    /// while a shop that hires us has this tenant: 0 until its job is taken, 1 until it is handed over, then 2
    Tenant(&'static str, u8),
    /// from so many closed rounds on, while this client has an order with us, or one to give
    Client(&'static str, u8),
}

pub fn rounds_closed(state: &GameState) -> u8 {
    state.milestones_reached.len() as u8
}

fn index(id: &str) -> usize {
    AREAS.iter().position(|a| a.id == id).unwrap_or_else(|| panic!("no area is called {id}"))
}

/// A box the player can't walk into.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Block {
    pub lo: Vec3,
    pub hi: Vec3,
    pub when: When,
}

impl Block {
    fn hits(&self, p: Vec2, feet_y: f32, radius: f32) -> bool {
        feet_y < self.hi.y
            && feet_y + BODY > self.lo.y
            && p.x + radius > self.lo.x
            && p.x - radius < self.hi.x
            && p.y + radius > self.lo.z
            && p.y - radius < self.hi.z
    }
}

/// One model of a building.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Piece {
    pub model: Placed,
    /// part of a roof: left out of the view from above
    pub roof: bool,
    /// goes up when its area is bought
    pub shutter: bool,
    pub when: When,
    /// stands or hangs in a room, so the sun outside never reaches it
    pub indoors: bool,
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
    /// every other lamp, like the black squares of a chessboard: enough where light is dear
    pub even: bool,
}

/// What a floor is laid with.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Finish {
    /// the Garage and everything outdoors
    Concrete,
    /// the office hall: concrete again, but polished
    Polished,
    /// the second floor
    Carpet,
    /// the annex
    Epoxy,
    /// the data center: raised tiles with the cables under them
    Raised,
    /// the back room of a shop: its floor is part of its model
    Built,
}

/// One closed room, around the cells of its area (or of a job).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Room {
    pub area: &'static AreaDef,
    /// its inner corners: the floor at the north-west, the roof's underside at the south-east
    pub lo: Vec3,
    pub hi: Vec3,
    /// its lamps, in `Campus::lamps`
    pub lamps: (usize, usize),
    pub finish: Finish,
}

impl Room {
    pub fn holds(&self, p: Vec3) -> bool {
        p.x > self.lo.x && p.x < self.hi.x && p.z > self.lo.z && p.z < self.hi.z && p.y > self.lo.y - 0.1 && p.y < self.hi.y
    }

    /// The bounced light baked for it (`crates/game3d/models/bake.py`), under the assets folder.
    pub fn light(&self, what: &str) -> String {
        format!("light/{}_{what}.ktx2", self.area.id)
    }
}

pub struct Campus {
    pub rooms: Vec<Room>,
    pub pieces: Vec<Piece>,
    pub lamps: Vec<Lamp>,
    pub blocks: Vec<Block>,
}

// ------------------------------------------------------------------ what each room is like

/// The models a room is made of.
struct Style {
    window: &'static str,
    plain: &'static str,
    door: &'static str,
    gate: &'static str,
    post: &'static str,
    corner: &'static str,
    lamp: &'static str,
    /// what its lamps give, and their linear colour
    lumens: f32,
    rgb: [f32; 3],
}

macro_rules! style {
    ($name:literal, $lumens:expr, $rgb:expr) => {
        Style {
            window: concat!("models/", $name, "_wall.gltf"),
            plain: concat!("models/", $name, "_plain.gltf"),
            door: concat!("models/", $name, "_door.gltf"),
            gate: concat!("models/", $name, "_gate.gltf"),
            post: concat!("models/", $name, "_post.gltf"),
            corner: concat!("models/", $name, "_corner.gltf"),
            lamp: concat!("models/", $name, "_lamp.gltf"),
            lumens: $lumens,
            rgb: $rgb,
        }
    };
}

const GARAGE: Style = Style {
    window: "models/room_wall.gltf",
    plain: "models/room_wall_plain.gltf",
    door: "models/room_wall_door.gltf",
    gate: "models/room_gate.gltf",
    post: "models/room_post.gltf",
    corner: "models/room_corner.gltf",
    lamp: "models/room_lamp.gltf",
    lumens: 4_200_000.0,
    rgb: [1.0, 0.86, 0.68],
};
const OFFICE: Style = style!("office", 5_600_000.0, [1.0, 0.92, 0.80]);
const ANNEX: Style = style!("annex", 4_200_000.0, [0.90, 0.96, 1.0]);
const DATA: Style = style!("data", 6_500_000.0, [0.70, 0.88, 1.0]);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Side {
    North,
    East,
    South,
    West,
}

const SIDES: [Side; 4] = [Side::North, Side::East, Side::South, Side::West];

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
}

/// A run of bays along one wall.
type Bays = (Side, RangeInclusive<i32>);

/// How one room is laid out. Bays are counted from the north or west end of their wall.
struct Plan {
    area: &'static str,
    style: &'static Style,
    finish: Finish,
    gates: &'static [Bays],
    doors: &'static [Bays],
    /// bays without a window: behind signs and tall props
    plain: &'static [Bays],
    /// the sign: on which wall, metres along it, and its model
    sign: (Side, f32, &'static str),
    /// what stands along the walls: side, metres along it, prop (index into `PROPS`)
    along: &'static [(Side, f32, usize)],
}

/// The props: file, half width and depth of what blocks the way (metres).
const PROPS: [(&str, Vec2); 20] = [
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
    ("models/prop_reception.gltf", Vec2::new(2.5, 1.0)),
    ("models/prop_meeting.gltf", Vec2::new(2.9, 1.7)),
    ("models/prop_shelves.gltf", Vec2::new(2.7, 0.4)),
    ("models/prop_lab.gltf", Vec2::new(2.4, 1.1)),
    ("models/prop_cooler.gltf", Vec2::new(2.5, 1.0)),
    ("models/prop_tapes.gltf", Vec2::new(2.1, 0.8)),
    ("models/prop_table.gltf", Vec2::new(2.3, 1.2)),
];
const WORKBENCH: usize = 0;
const RACK: usize = 1;
const LOUNGE: usize = 2;
const LOCKERS: usize = 3;
const ELECTRICAL: usize = 4;
const PALLETS: usize = 5;
const FORKLIFT: usize = 6;
const CAR: usize = 7;
const WHITEBOARD: usize = 8;
const VENDING: usize = 9;
const BOXES: usize = 10;
const PLANT: usize = 11;
const ARCADE: usize = 12;
const RECEPTION: usize = 13;
const MEETING: usize = 14;
const SHELVES: usize = 15;
const LAB: usize = 16;
const COOLER: usize = 17;
const TAPES: usize = 18;
const TABLE: usize = 19;

const PLANS: [Plan; 5] = {
    use Side::*;
    [
        Plan {
            area: "garage",
            style: &GARAGE,
            finish: Finish::Concrete,
            gates: &[(East, 2..=3), (South, 6..=6)],
            doors: &[(West, 3..=3), (East, 5..=5)],
            plain: &[(North, 4..=6), (West, 1..=1)],
            sign: (North, 44.0, "models/room_sign.gltf"),
            along: &[
                (North, 5.0, CAR),
                (North, 12.0, WORKBENCH),
                (North, 20.0, LOCKERS),
                (North, 28.5, PLANT),
                (North, 34.0, WHITEBOARD),
                (North, 44.0, LOUNGE),
                (North, 52.5, ARCADE),
                (North, 59.5, PLANT),
                (North, 68.0, VENDING),
                (North, 76.0, RACK),
                (North, 83.0, BOXES),
                (West, 12.0, ELECTRICAL),
                (West, 20.5, RACK),
                (West, 36.0, PALLETS),
                (East, 8.0, FORKLIFT),
                (East, 36.0, ELECTRICAL),
                (South, 12.0, RACK),
                (South, 28.0, PALLETS),
                (South, 36.0, BOXES),
                (South, 68.0, LOCKERS),
                (South, 77.0, RACK),
            ],
        },
        Plan {
            area: "office-hall",
            style: &OFFICE,
            finish: Finish::Polished,
            gates: &[(West, 2..=3), (South, 8..=9)],
            doors: &[(East, 8..=8), (South, 2..=2)],
            plain: &[(North, 2..=4), (North, 8..=9), (West, 6..=7)],
            sign: (North, 72.0, "models/campus_sign_hall.gltf"),
            along: &[
                (West, 8.0, LOUNGE),
                (West, 37.0, RECEPTION),
                (West, 47.0, SHELVES),
                (West, 54.0, PLANT),
                (West, 62.0, WHITEBOARD),
                (West, 71.0, VENDING),
                (West, 81.0, BOXES),
                (North, 4.0, PLANT),
                (North, 46.0, PLANT),
                (North, 53.0, MEETING),
                (North, 72.0, LOUNGE),
                (North, 84.0, PLANT),
                (North, 91.0, MEETING),
                (North, 101.0, SHELVES),
                (North, 110.0, WHITEBOARD),
                (North, 119.0, RACK),
                (North, 130.0, BOXES),
                (East, 9.0, RACK),
                (East, 21.0, PALLETS),
                (East, 36.0, ELECTRICAL),
                (East, 52.0, LOCKERS),
                (East, 60.0, PLANT),
                (East, 78.0, VENDING),
                (South, 10.0, ELECTRICAL),
                (South, 32.0, PALLETS),
                (South, 44.0, RACK),
                (South, 56.0, PLANT),
                (South, 88.0, PLANT),
                (South, 98.0, SHELVES),
                (South, 112.0, BOXES),
                (South, 124.0, RACK),
            ],
        },
        Plan {
            area: "second-floor",
            style: &OFFICE,
            finish: Finish::Carpet,
            gates: &[(East, BRIDGE_BAY..=BRIDGE_BAY)],
            doors: &[(South, 3..=3)],
            plain: &[(North, 8..=9), (West, 5..=6), (South, 11..=12)],
            sign: (North, 72.0, "models/campus_sign_floor.gltf"),
            along: &[
                (North, 8.0, SHELVES),
                (North, 46.0, PLANT),
                (North, 54.0, TABLE),
                (North, 72.0, LOUNGE),
                (North, 84.0, ARCADE),
                (North, 94.0, MEETING),
                (North, 106.0, VENDING),
                (North, 116.0, SHELVES),
                (North, 128.0, WHITEBOARD),
                (West, 10.0, MEETING),
                (West, 22.0, WHITEBOARD),
                (West, 32.0, SHELVES),
                (West, 40.0, PLANT),
                (West, 50.0, LOUNGE),
                (West, 64.0, TABLE),
                (West, 78.0, MEETING),
                (East, 12.0, SHELVES),
                (East, 26.0, LOCKERS),
                (East, 56.0, PLANT),
                (East, 68.0, BOXES),
                (South, 12.0, LOCKERS),
                (South, 42.0, SHELVES),
                (South, 56.0, PLANT),
                (South, 72.0, VENDING),
                (South, 92.0, SHELVES),
                (South, 110.0, WHITEBOARD),
                (South, 126.0, PLANT),
            ],
        },
        Plan {
            area: "annex",
            style: &ANNEX,
            finish: Finish::Epoxy,
            gates: &[(West, BRIDGE_BAY..=BRIDGE_BAY)],
            doors: &[(East, 8..=8)],
            plain: &[(North, 5..=7), (South, 2..=3)],
            sign: (North, 52.0, "models/campus_sign_annex.gltf"),
            along: &[
                (North, 9.0, LAB),
                (North, 21.0, COOLER),
                (North, 33.0, LAB),
                (North, 46.0, SHELVES),
                (North, 58.0, LAB),
                (North, 72.0, WHITEBOARD),
                (North, 84.0, PLANT),
                (North, 95.0, ELECTRICAL),
                (West, 10.0, TAPES),
                (West, 24.0, LAB),
                (West, 57.0, LAB),
                (West, 72.0, SHELVES),
                (East, 12.0, RACK),
                (East, 30.0, LAB),
                (East, 48.0, PALLETS),
                (East, 78.0, PLANT),
                (South, 12.0, ELECTRICAL),
                (South, 30.0, LOCKERS),
                (South, 48.0, SHELVES),
                (South, 66.0, PALLETS),
                (South, 88.0, LAB),
            ],
        },
        Plan {
            area: "data-center",
            style: &DATA,
            finish: Finish::Raised,
            gates: &[(North, 1..=1)],
            doors: &[(East, 4..=4)],
            plain: &[(South, 7..=9), (North, 4..=4), (North, 8..=8), (North, 12..=12), (West, 3..=3), (East, 2..=2)],
            sign: (South, 68.0, "models/campus_sign_data.gltf"),
            along: &[
                (North, 26.0, TAPES),
                (North, 40.0, COOLER),
                (North, 54.0, COOLER),
                (North, 66.0, TAPES),
                (North, 80.0, COOLER),
                (North, 94.0, COOLER),
                (North, 108.0, TAPES),
                (North, 122.0, ELECTRICAL),
                (West, 12.0, ELECTRICAL),
                (West, 28.0, COOLER),
                (West, 45.0, TAPES),
                (East, 12.0, TAPES),
                (East, 27.0, COOLER),
                (East, 50.0, ELECTRICAL),
                (South, 10.0, COOLER),
                (South, 26.0, TAPES),
                (South, 42.0, COOLER),
                (South, 62.0, ELECTRICAL),
                (South, 75.0, ELECTRICAL),
                (South, 91.0, COOLER),
                (South, 105.0, TAPES),
                (South, 121.0, COOLER),
            ],
        },
    ]
};

impl Plan {
    fn def(&self) -> &'static AreaDef {
        area(self.area).expect("plans are for areas")
    }

    /// Inner corners of the room.
    fn inner(&self) -> (Vec3, Vec3) {
        let a = self.def();
        let lo = corner(a.x, a.row()) - Vec3::new(AISLE, 0.0, AISLE);
        (lo, lo + Vec3::new(self.bays(Side::North) as f32 * BAY, ROOF, self.bays(Side::West) as f32 * BAY))
    }

    fn bays(&self, side: Side) -> i32 {
        let a = self.def();
        if matches!(side, Side::North | Side::South) { a.width / 2 + 1 } else { a.height / 2 + 1 }
    }

    /// The point `along` metres from a wall's north or west end, `off` metres into the room.
    fn at(&self, side: Side, along: f32, off: f32) -> Vec3 {
        let (lo, hi) = self.inner();
        match side {
            Side::North => Vec3::new(lo.x + along, lo.y, lo.z + off),
            Side::East => Vec3::new(hi.x - off, lo.y, lo.z + along),
            Side::South => Vec3::new(lo.x + along, lo.y, hi.z - off),
            Side::West => Vec3::new(lo.x + off, lo.y, lo.z + along),
        }
    }

    /// A block from `a` to `b` metres along a wall, from `near` to `far` metres into the room.
    fn block(&self, side: Side, (a, b): (f32, f32), (near, far): (f32, f32), tall: f32, when: When) -> Block {
        let (p, q) = (self.at(side, a, near), self.at(side, b, far));
        Block { lo: p.min(q), hi: p.max(q) + Vec3::Y * tall, when }
    }

    fn panel(&self, side: Side, bay: i32) -> &'static str {
        let among = |list: &[Bays]| list.iter().any(|(s, bays)| *s == side && bays.contains(&bay));
        let s = self.style;
        if among(self.gates) {
            s.gate
        } else if among(self.doors) {
            s.door
        } else if among(self.plain) {
            s.plain
        } else {
            s.window
        }
    }
}

// ------------------------------------------------------------------ putting it together

const SHUTTER: &str = "models/campus_shutter.gltf";
const TRUSS: &str = "models/room_truss.gltf";
const ROOF_SOLID: &str = "models/room_roof.gltf";
const ROOF_LIGHT: &str = "models/room_roof_skylight.gltf";
const DUCT: &str = "models/room_duct.gltf";

/// Lamps hang in rows of this many or more, north to south, this far apart.
const LAMP_GAP: f32 = 16.0;
/// Lumens of a lamp in a back room: it hangs low.
const BACK_ROOM_LAMP: f32 = 420_000.0;
/// The shop in front of it is seen by an eye that is used to daylight.
const SHOP_LAMP: f32 = 1_300_000.0;

/// The campus (put together once).
pub fn campus() -> &'static Campus {
    static CAMPUS: OnceLock<Campus> = OnceLock::new();
    CAMPUS.get_or_init(|| {
        let mut c = Campus { rooms: Vec::new(), pieces: Vec::new(), lamps: Vec::new(), blocks: Vec::new() };
        for plan in &PLANS {
            c.build(plan);
        }
        c.join_them_up();
        c.grounds();
        c.neighbours();
        c.back_rooms();
        c.lobby();
        c
    })
}

/// A small lamp of a shop or a back room.
fn lamp(pos: Vec3, lumens: f32) -> Lamp {
    Lamp { pos, lumens, reach: 9.0, angle: 1.2, rgb: [1.0, 0.93, 0.82], even: true }
}

impl Campus {
    fn put(&mut self, file: &'static str, pos: Vec3, yaw: f32, roof: bool, when: When) {
        self.pieces.push(Piece { model: Placed { file, pos, yaw }, roof, shutter: file == SHUTTER, when, indoors: false });
    }

    /// Something in a room, rather than a part of its walls, floor or roof.
    fn furnish(&mut self, file: &'static str, pos: Vec3, yaw: f32, roof: bool) {
        self.put(file, pos, yaw, roof, When::Always);
        self.pieces.last_mut().expect("just put there").indoors = true;
    }

    fn room(&self, id: &str) -> &Room {
        self.rooms.iter().find(|r| r.area.id == id).expect("every room is built")
    }

    fn build(&mut self, plan: &Plan) {
        let (lo, hi) = plan.inner();
        let s = plan.style;
        let first_lamp = self.lamps.len();
        for side in SIDES {
            let bays = plan.bays(side);
            for bay in 0..bays {
                self.put(plan.panel(side, bay), plan.at(side, (bay as f32 + 0.5) * BAY, 0.0), side.yaw(), false, When::Always);
            }
            for joint in 1..bays {
                let a = joint as f32 * BAY;
                self.put(s.post, plan.at(side, a, 0.0), side.yaw(), false, When::Always);
                self.blocks.push(plan.block(side, (a - 0.25, a + 0.25), (0.0, POST), ROOF, When::Always));
            }
            // solid wall between the gates' openings
            let mut from = -WALL;
            for b in (0..bays).filter(|&b| plan.panel(side, b) == s.gate) {
                let mid = (b as f32 + 0.5) * BAY;
                self.blocks.push(plan.block(side, (from, mid - GATE / 2.0), (-WALL, 0.05), LEVEL_HEIGHT, When::Always));
                from = mid + GATE / 2.0;
            }
            self.blocks.push(plan.block(side, (from, bays as f32 * BAY + WALL), (-WALL, 0.05), LEVEL_HEIGHT, When::Always));
        }
        for (x, z) in [(lo.x, lo.z), (hi.x, lo.z), (hi.x, hi.z), (lo.x, hi.z)] {
            self.put(s.corner, Vec3::new(x, lo.y, z), 0.0, false, When::Always);
        }
        let (side, along, sign) = plan.sign;
        self.furnish(sign, plan.at(side, along, 0.0), side.yaw(), false);
        for &(side, along, prop) in plan.along {
            let (file, half) = PROPS[prop];
            // backs stand clear of the columns and pipes
            self.furnish(file, plan.at(side, along, 0.35 + half.y), side.yaw(), false);
            self.blocks.push(plan.block(side, (along - half.x, along + half.x), (0.0, 0.35 + 2.0 * half.y), OVERHEAD, When::Always));
        }
        if plan.area == "garage" {
            // the laptop that all of it began with, on the lounge's table
            let (at, yaw) = cinema::AURORA_AT;
            self.furnish(cinema::AURORA, at, yaw, false);
        }
        self.cover(plan);
        // Lamps hang under every other joint, and under the last one, so that no wall is left in the dark.
        let across = ((hi.z - lo.z) / LAMP_GAP).round() as i32;
        let margin = (hi.z - lo.z - (across - 1) as f32 * LAMP_GAP) / 2.0;
        let last = plan.bays(Side::North) - 1;
        for joint in (1..=last).filter(|j| j % 2 == 1 || *j == last) {
            for k in 0..across {
                let at = Vec3::new(lo.x + joint as f32 * BAY, lo.y, lo.z + margin + k as f32 * LAMP_GAP);
                self.furnish(s.lamp, at, 0.0, true);
                self.lamps.push(Lamp { pos: at + Vec3::Y * 10.45, lumens: s.lumens, reach: 26.0, angle: 1.15, rgb: s.rgb, even: (joint / 2 + k) % 2 == 0 });
            }
        }
        self.rooms.push(Room { area: plan.def(), lo, hi, lamps: (first_lamp, self.lamps.len()), finish: plan.finish });
    }

    /// Put a roof on a room, or the floor above.
    fn cover(&mut self, plan: &Plan) {
        let (lo, hi) = plan.inner();
        let mid = (lo + hi) / 2.0;
        let strips = plan.bays(Side::North);
        let x = |i: i32| lo.x + (i as f32 + 0.5) * BAY;
        if plan.area == "garage" {
            for joint in 1..strips {
                self.furnish(TRUSS, Vec3::new(lo.x + joint as f32 * BAY, lo.y, mid.z), 0.0, true);
            }
            for i in 0..strips {
                for k in 0..plan.bays(Side::West) {
                    // two strips of skylights along the room
                    let file = if k == 1 || k == 4 { ROOF_LIGHT } else { ROOF_SOLID };
                    self.put(file, Vec3::new(x(i), lo.y, lo.z + (k as f32 + 0.5) * BAY), 0.0, true, When::Always);
                }
                for z in [lo.z + 2.4, hi.z - 2.4] {
                    self.furnish(DUCT, Vec3::new(x(i), lo.y, z), if z < mid.z { 0.0 } else { PI }, true);
                }
            }
            return;
        }
        for i in 0..strips {
            let file = match plan.area {
                "office-hall" if x(i) < STAIRS_TOP && x(i) > STAIRS_TOP - BAY => "models/campus_deck_hole.gltf",
                "office-hall" => "models/campus_deck.gltf",
                "data-center" => "models/campus_roof_data.gltf",
                _ if i % 3 == 1 => "models/campus_roof_sky.gltf",
                _ => "models/campus_roof.gltf",
            };
            self.put(file, Vec3::new(x(i), lo.y, mid.z), 0.0, true, When::Always);
        }
    }

    /// Everything one walks through or up from one building to the next, and what shuts it.
    fn join_them_up(&mut self) {
        let (hall, floor, annex) = (*self.room("office-hall"), *self.room("second-floor"), *self.room("annex"));
        let garage = *self.room("garage");
        let shut = |c: &mut Campus, plan: &Plan, side: Side, bay: i32, id: &'static str| {
            let mid = (bay as f32 + 0.5) * BAY;
            c.put(SHUTTER, plan.at(side, mid, 0.0), side.yaw(), false, When::ForSale(id));
            c.blocks.push(plan.block(side, (mid - GATE / 2.0, mid + GATE / 2.0), (-0.3, 0.05), LEVEL_HEIGHT, When::ForSale(id)));
        };
        let plan = |id: &str| PLANS.iter().find(|p| p.area == id).expect("a plan for every room");
        for bay in [2, 3] {
            shut(self, plan("garage"), Side::East, bay, "office-hall");
        }
        for bay in [8, 9] {
            shut(self, plan("office-hall"), Side::South, bay, "office-hall");
        }
        shut(self, plan("second-floor"), Side::East, BRIDGE_BAY, "annex");
        shut(self, plan("data-center"), Side::North, 1, "data-center");

        // the covered way from the Garage to the hall
        let g = GATES[0];
        let (a, b) = (corner(g.x, g.y), corner(g.x, g.y + g.height));
        let (west, east) = (garage.hi.x + WALL, hall.lo.x - WALL);
        let mid = (garage.lo.z + 3.0 * BAY).max(a.z);
        debug_assert!(mid < b.z);
        self.put("models/campus_passage.gltf", Vec3::new((west + east) / 2.0, 0.0, mid), 0.0, true, When::Always);
        for z in [mid - 7.75, mid + 7.75] {
            self.wall_off(Vec3::new(west - 0.1, 0.0, z - 0.15), Vec3::new(east + 0.1, LEVEL_HEIGHT, z + 0.15), When::Always);
        }

        // the stairs, and the railing round the opening they come out of
        let foot = Vec3::new(STAIRS_FOOT, hall.lo.y, hall.lo.z);
        self.furnish("models/campus_stairs.gltf", foot, PI, false);
        self.put("models/campus_barrier.gltf", foot - Vec3::X * 0.8, PI, false, When::ForSale("second-floor"));
        let well = Vec3::new(STAIRS_TOP - BAY, floor.lo.y, floor.lo.z);
        self.put("models/campus_stairwell.gltf", well, PI, false, When::Always);
        self.wall_off(foot - Vec3::X, foot + Vec3::new(-0.6, OVERHEAD, STAIRS_WIDTH), When::ForSale("second-floor"));
        self.wall_off(well + Vec3::new(-0.05, 0.0, 0.0), well + Vec3::new(0.05, OVERHEAD, STAIRWELL), When::Always);
        self.wall_off(well + Vec3::new(-0.05, 0.0, STAIRWELL), well + Vec3::new(BAY, OVERHEAD, STAIRWELL + 0.1), When::Always);

        // the skybridge
        let z = floor.lo.z + (BRIDGE_BAY as f32 + 0.5) * BAY;
        self.put("models/campus_skybridge.gltf", Vec3::new(floor.hi.x, floor.lo.y, z), PI, false, When::Always);
        for side in [-1.0, 1.0] {
            let y = z + side * (GATE / 2.0 + 0.1);
            self.wall_off(
                Vec3::new(floor.hi.x - 0.1, floor.lo.y, y - 0.12),
                Vec3::new(annex.lo.x + 0.1, floor.lo.y + LEVEL_HEIGHT, y + 0.12),
                When::Always,
            );
        }

        // what the annex stands on: a depot that is not ours
        for side in SIDES {
            let p = plan("annex");
            for bay in 0..p.bays(side) {
                let at = p.at(side, (bay as f32 + 0.5) * BAY, 0.0);
                self.put("models/campus_annex_base.gltf", at.with_y(0.0), side.yaw(), false, When::Always);
            }
        }
        let thick = Vec3::new(WALL, 0.0, WALL);
        self.wall_off((annex.lo - thick).with_y(0.0), (annex.hi + thick).with_y(annex.lo.y - 0.5), When::Always);
    }

    fn wall_off(&mut self, lo: Vec3, hi: Vec3, when: When) {
        self.blocks.push(Block { lo, hi, when });
    }

    /// A model of the library, solid where its card says so.
    fn put_solid(&mut self, at: Placed, when: When) {
        self.put(at.file, at.pos, at.yaw, false, when);
        for (lo, hi) in library::solids(at) {
            self.wall_off(lo, hi, when);
        }
    }

    /// The street across the avenue.
    fn neighbours(&mut self) {
        for (at, when) in row::pieces() {
            self.put_solid(at, when);
            let piece = self.pieces.last_mut().expect("just put there");
            piece.roof = row::is_roof(at.file);
        }
    }

    /// The rooms behind the shops that hire the company: their lamps and their doors. (`row` has their walls.)
    fn back_rooms(&mut self) {
        for b in row::BACK_ROOMS.iter().filter(|_| row::OPEN) {
            self.lamps.extend(b.shop_lamps.map(|pos| lamp(pos, SHOP_LAMP)));
            let first = self.lamps.len();
            self.lamps.extend(b.lamps.map(|pos| lamp(pos, BACK_ROOM_LAMP)));
            let shut = When::ForSale(b.job);
            self.put(b.door[0], b.at, 0.0, false, shut);
            self.wall_off(b.way.0, b.way.1, shut);
            self.put_solid(Placed { file: b.door[1], pos: b.at, yaw: 0.0 }, When::Owned(b.job));
            let area = &job(b.job).expect("back rooms are for jobs").room;
            self.rooms.push(Room { area, lo: b.lo, hi: b.hi, lamps: (first, self.lamps.len()), finish: Finish::Built });
        }
    }

    /// The company's lobby; its roof is off in the view from above.
    fn lobby(&mut self) {
        if !lobby::OPEN {
            return;
        }
        self.put_solid(lobby::HOUSE, When::Always);
        self.put_solid(lobby::ROOF, When::Always);
        self.pieces.last_mut().expect("just put there").roof = true;
        self.lamps.extend(lobby::LAMPS.map(|at| lamp(lobby::AT + at, SHOP_LAMP)));
    }

    /// What stands outdoors: the fence, the yard and its trees.
    fn grounds(&mut self) {
        let (lo, hi) = bounds();
        let w = 32.0;
        let (nx, nz) = (((hi.x - lo.x) / w).round() as i32, ((hi.y - lo.y) / w).round() as i32);
        for i in 0..nx {
            for z in [lo.y, hi.y] {
                self.put("models/yard_fence.gltf", Vec3::new(lo.x + (i as f32 + 0.5) * w, 0.0, z), 0.0, false, When::Always);
            }
        }
        for i in 0..nz {
            for x in [lo.x, hi.x] {
                let at = Vec3::new(x, 0.0, lo.y + (i as f32 + 0.5) * w);
                if row::OPEN && x == lo.x && at.z == row::MIDDLE {
                    self.put_solid(Placed { file: "models/yard_fence_gate.gltf", pos: at, yaw: FRAC_PI_2 }, When::Always);
                } else {
                    self.put("models/yard_fence.gltf", at, FRAC_PI_2, false, When::Always);
                }
            }
        }
        // hoarding round the yard until it is ours
        let yard = area("campus-yard").expect("there is a yard");
        let (a, b) = (corner(yard.x, yard.row()), corner(yard.x + yard.width, yard.row() + yard.height));
        let out = 1.0;
        let sale = When::ForSale("campus-yard");
        let (nx, nz) = (yard.width / 2, yard.height / 2);
        for i in 0..nx {
            let x = a.x + (i as f32 + 0.5) * BAY;
            self.put("models/yard_hoarding.gltf", Vec3::new(x, 0.0, a.z - out), 0.0, false, sale);
            self.put("models/yard_hoarding.gltf", Vec3::new(x, 0.0, b.z + out), PI, false, sale);
        }
        for i in 0..nz {
            let z = a.z + (i as f32 + 0.5) * BAY;
            self.put("models/yard_hoarding.gltf", Vec3::new(a.x - out, 0.0, z), FRAC_PI_2, false, sale);
            self.put("models/yard_hoarding.gltf", Vec3::new(b.x + out, 0.0, z), -FRAC_PI_2, false, sale);
        }
        self.wall_off(a - Vec3::new(out, 0.0, out), b + Vec3::new(out, OVERHEAD, out), sale);

        let solid = |c: &mut Campus, file, at: Vec2, yaw: f32, half: f32, tall: f32| {
            let at = Vec3::new(at.x, 0.0, at.y);
            c.put(file, at, yaw, false, When::Always);
            c.wall_off(at - Vec3::new(half, 0.0, half), at + Vec3::new(half, tall, half), When::Always);
        };
        for (i, &(x, z)) in TREES.iter().enumerate() {
            // every third one is slim
            let file = if i % 3 == 1 { "models/yard_slim_tree.gltf" } else { "models/yard_tree.gltf" };
            solid(self, file, Vec2::new(x, z), i as f32 * 1.9, 0.35, LEVEL_HEIGHT);
        }
        for &(x, from, to) in &HEDGES {
            for i in 0..((to - from) / 4.0) as i32 {
                self.put("models/yard_hedge.gltf", Vec3::new(x, 0.0, from + 2.0 + i as f32 * 4.0), FRAC_PI_2, false, When::Always);
            }
            self.wall_off(Vec3::new(x - 0.5, 0.0, from), Vec3::new(x + 0.5, OVERHEAD, to), When::Always);
        }
        // bushes round the monument, and in twos and threes on the lawns
        for i in 0..10 {
            let a = (i as f32 + 0.5) / 10.0 * 2.0 * PI;
            solid(self, "models/yard_shrub.gltf", Vec2::new(MONUMENT.0 + 4.6 * a.cos(), MONUMENT.1 + 4.6 * a.sin()), i as f32 * 2.3, 0.6, OVERHEAD);
        }
        for (i, &(x, z)) in TREES.iter().enumerate().filter(|(i, _)| i % 2 == 0) {
            for k in 0..2 + i % 3 {
                let a = i as f32 * 1.3 + k as f32 * 0.8;
                solid(self, "models/yard_shrub.gltf", Vec2::new(x + 2.6 * a.cos(), z + 2.6 * a.sin()), a * 3.0, 0.6, OVERHEAD);
            }
        }
        solid(self, "models/yard_monument.gltf", Vec2::new(MONUMENT.0, MONUMENT.1), FRAC_PI_2, 2.1, LEVEL_HEIGHT);
        for &(x, z, yaw) in &BENCHES {
            solid(self, "models/yard_bench.gltf", Vec2::new(x, z), yaw, 0.5, OVERHEAD);
        }
        for &(x, z, yaw) in &STREET_LAMPS {
            solid(self, "models/yard_lamp.gltf", Vec2::new(x, z), yaw, 0.2, OVERHEAD);
        }
    }
}

/// Trees and the rest, where nothing is ever built (metres).
const TREES: [(f32, f32); 68] = [
    (0.0, -13.0),
    (26.0, -13.5),
    (55.0, -13.0),
    (100.0, -13.0),
    (140.0, -13.5),
    (182.0, -13.0),
    (236.0, -12.0),
    (238.0, 14.0),
    (237.0, 62.0),
    (12.0, 66.0),
    (31.0, 82.0),
    (8.0, 104.0),
    (52.0, 98.0),
    (26.0, 128.0),
    (60.0, 134.0),
    (12.0, 160.0),
    (44.0, 172.0),
    (66.0, 190.0),
    (20.0, 206.0),
    (52.0, 222.0),
    (236.0, 98.0),
    (262.0, 112.0),
    (288.0, 98.0),
    (320.0, 116.0),
    (346.0, 100.0),
    (300.0, 142.0),
    (334.0, 160.0),
    (250.0, 158.0),
    (276.0, 186.0),
    (318.0, 204.0),
    (240.0, 212.0),
    (16.0, 185.0),
    (24.0, 220.0),
    (-14.0, 136.0),
    (31.0, 168.0),
    (-1.0, 215.0),
    (15.0, 76.0),
    (-15.0, 207.0),
    (33.0, 208.0),
    (11.0, 173.0),
    (29.0, 107.0),
    (3.0, 83.0),
    (-8.0, 65.0),
    (0.0, 160.0),
    (34.0, 193.0),
    (45.0, 150.0),
    (62.0, 170.0),
    (58.0, 121.0),
    (67.0, 117.0),
    (59.0, 212.0),
    (46.0, 181.0),
    (263.0, 224.0),
    (265.0, 197.0),
    (350.0, 222.0),
    (282.0, 142.0),
    (303.0, 199.0),
    (255.0, 196.0),
    (334.0, 211.0),
    (246.0, 223.0),
    (253.0, 140.0),
    (313.0, 219.0),
    (281.0, 220.0),
    (279.0, 118.0),
    (251.0, 114.0),
    (322.0, 230.0),
    (261.0, 101.0),
    (356.0, 167.0),
    (289.0, 126.0),
];
/// Hedges run north to south: x, from, to.
const HEDGES: [(f32, f32, f32); 5] = [(38.4, 48.0, 88.0), (57.6, 48.0, 60.0), (57.6, 68.0, 88.0), (233.8, 86.0, 114.0), (74.4, 110.0, 126.0)];
const MONUMENT: (f32, f32) = (238.0, 128.0);
const BENCHES: [(f32, f32, f32); 4] = [(230.0, 118.0, FRAC_PI_2), (230.0, 138.0, FRAC_PI_2), (72.0, 112.0, -FRAC_PI_2), (72.0, 128.0, -FRAC_PI_2)];
const STREET_LAMPS: [(f32, f32, f32); 7] =
    [(54.0, 52.0, FRAC_PI_2), (54.0, 80.0, FRAC_PI_2), (77.0, 104.0, -FRAC_PI_2), (77.0, 136.0, -FRAC_PI_2), (228.0, 96.0, FRAC_PI_2), (228.0, 146.0, FRAC_PI_2), (112.0, 153.0, 0.0)];

/// Every model file of the campus.
pub fn model_files() -> Vec<&'static str> {
    let mut files: Vec<&'static str> = campus().pieces.iter().map(|p| p.model.file).collect();
    files.sort_unstable();
    files.dedup();
    files
}

// ------------------------------------------------------------------ walking and looking

/// The corners of the ground inside the fence.
pub fn bounds() -> (Vec2, Vec2) {
    let lo = Vec2::splat(-20.0);
    (lo, lo + Vec2::new(384.0, 256.0))
}

/// May somebody be here at all: inside the fence, or in the street outside its west gate?
pub fn within(p: Vec2, radius: f32) -> bool {
    let (lo, hi) = bounds();
    let inside = |lo: Vec2, hi: Vec2| p.cmpge(lo).all() && p.cmple(hi).all();
    inside(lo + radius, hi - radius) || row::OPEN && row::grounds().into_iter().any(|(lo, hi)| inside(lo, hi))
}

/// How high the stairs are at `x`.
fn stairs_at(x: f32) -> f32 {
    ((x - STAIRS_FOOT) / (STAIRS_TOP - STAIRS_FOOT)).clamp(0.0, 1.0) * LEVEL_HEIGHT
}

/// The stairs' place on the ground.
fn on_stairs(p: Vec2, margin: f32) -> bool {
    let wall = campus().room("office-hall").lo.z;
    p.x > STAIRS_FOOT - margin && p.x < STAIRS_TOP && p.y > wall - margin && p.y < wall + STAIRS_WIDTH + margin
}

/// The highest floor at `p` that is not over `top`: the ground, an upper floor, the stairs or the bridge.
pub fn ground_at(p: Vec2, top: f32) -> f32 {
    let mut ground: f32 = 0.0;
    if on_stairs(p, 0.0) && stairs_at(p.x) <= top {
        ground = stairs_at(p.x);
    }
    if top >= LEVEL_HEIGHT && upstairs(p) { LEVEL_HEIGHT } else { ground }
}

/// The air inside the skybridge, from the second floor's wall to the annex's.
pub fn skybridge() -> (Vec3, Vec3) {
    let c = campus();
    let (floor, annex) = (c.room("second-floor"), c.room("annex"));
    let z = floor.lo.z + (BRIDGE_BAY as f32 + 0.5) * BAY;
    let half = GATE / 2.0 + 0.3;
    (Vec3::new(floor.hi.x, floor.lo.y, z - half), Vec3::new(annex.lo.x, floor.lo.y + 4.7, z + half))
}

/// Is there an upper floor here (the second floor, the bridge or the annex)?
fn upstairs(p: Vec2) -> bool {
    let c = campus();
    let (floor, annex) = (c.room("second-floor"), c.room("annex"));
    let within = |r: &Room| p.x > r.lo.x - WALL && p.x < r.hi.x + WALL && p.y > r.lo.z - WALL && p.y < r.hi.z + WALL;
    let well = p.x > STAIRS_TOP - BAY && p.x < STAIRS_TOP && p.y < floor.lo.z + STAIRWELL;
    let (lo, hi) = skybridge();
    let bridge = p.x > lo.x && p.x < hi.x && p.y > lo.z && p.y < hi.z;
    within(floor) && !well || within(annex) || bridge
}

/// Would someone at `p` with feet at `feet_y` stand inside a wall, a column, a prop or the stairs?
pub fn blocked(p: Vec2, feet_y: f32, radius: f32, deeds: Deeds) -> bool {
    if feet_y < LEVEL_HEIGHT - 0.5 && on_stairs(p, radius) {
        let wall = campus().room("office-hall").lo.z;
        let climb = stairs_at(p.x);
        // into the side of them, or over their railing
        if feet_y < climb - 0.8 || feet_y > 0.5 && p.y + radius > wall + STAIRS_WIDTH - 0.08 {
            return true;
        }
    }
    campus().blocks.iter().any(|b| b.hits(p, feet_y, radius) && deeds.holds(b.when))
}

/// Does a line of sight at this point end in a wall, a ceiling or a closed door? (Props are too small to
/// matter.)
pub fn hides(p: Vec3, deeds: Deeds) -> bool {
    let c = campus();
    let at = Vec2::new(p.x, p.z);
    for r in &c.rooms {
        let inside = |m: f32| p.x > r.lo.x - m && p.x < r.hi.x + m && p.z > r.lo.z - m && p.z < r.hi.z + m;
        let h = p.y - r.lo.y;
        if !inside(WALL) || !(0.0..LEVEL_HEIGHT).contains(&h) {
            continue;
        }
        let ceiling = h > r.hi.y - r.lo.y && !(on_stairs(at, 0.4) && p.x > STAIRS_TOP - BAY);
        if ceiling || !inside(0.0) && !(h < GATE_HEIGHT && !blocked(at, r.lo.y, 0.0, deeds)) {
            return true;
        }
    }
    let annex = c.room("annex");
    p.y < annex.lo.y && p.x > annex.lo.x - WALL && p.x < annex.hi.x + WALL && p.z > annex.lo.z - WALL && p.z < annex.hi.z + WALL
}

/// The room a point is in, by its place in `Campus::rooms`; none out of doors.
pub fn room_at(p: Vec3) -> Option<usize> {
    campus().rooms.iter().position(|r| r.holds(p))
}

/// The middle of the first shutter of an area, if it has one: where it sounds from.
pub fn shutter_of(id: &'static str) -> Option<Vec3> {
    campus().pieces.iter().find(|p| p.model.file == SHUTTER && p.when == When::ForSale(id)).map(|p| p.model.pos + Vec3::Y * GATE_HEIGHT / 2.0)
}

/// May the player be put down here: on a floor, clear of walls and props, and not in a building that is not
/// ours yet?
pub fn open_to(feet: Vec3, deeds: Deeds) -> bool {
    let p = Vec2::new(feet.x, feet.z);
    let ours = room_at(feet + Vec3::Y).is_none_or(|i| deeds.holds(When::Owned(campus().rooms[i].area.id)));
    ours && (ground_at(p, feet.y + 0.1) - feet.y).abs() < 0.1 && !blocked(p, feet.y, crate::player::RADIUS, deeds)
}

/// Is this point under a roof?
pub fn indoors(p: Vec3) -> bool {
    room_at(p).is_some()
}

/// Is there another floor over this point's room?
pub fn under_a_floor(p: Vec3) -> bool {
    p.y < LEVEL_HEIGHT - 1.0 && campus().room("office-hall").holds(p)
}

/// The `n` lamps nearest to the eye, by index: the ones worth lighting, and worth casting shadows. Their light
/// would go through a floor, so the ones upstairs are off until someone has nearly climbed up there.
pub fn nearest_lamps(eye: Vec3, n: usize) -> Vec<usize> {
    let lamps = &campus().lamps;
    let mut order: Vec<usize> = (0..lamps.len()).filter(|&i| lamps[i].pos.y < LEVEL_HEIGHT || eye.y > LEVEL_HEIGHT - 4.0).collect();
    // the ones on the eye's own storey first: a floor away they light little that it sees
    let away = |i: usize| lamps[i].pos.distance(eye) + if level_at(lamps[i].pos.y) == level_at(eye.y) { 0.0 } else { 2.0 * LEVEL_HEIGHT };
    order.sort_by(|&a, &b| away(a).total_cmp(&away(b)));
    order.truncate(n);
    order
}

/// The shutter of the Garage's south gate, which stands open once the company is there: only the opening of the game
/// shows it on its way up.
pub fn south_gate() -> Placed {
    let plan = PLANS.iter().find(|p| p.area == "garage").expect("there is a Garage");
    Placed { file: SHUTTER, pos: plan.at(Side::South, 6.5 * BAY, 0.0), yaw: Side::South.yaw() }
}

/// Where the company's sign hangs: outside, over that gate.
pub fn sign_place() -> (Vec3, f32) {
    (south_gate().pos + Vec3::new(0.0, GATE_HEIGHT + 0.95, WALL + 0.06), PI)
}

/// Where a new game begins: feet, yaw and pitch. In front of the whiteboard and the lounge,
/// with the sign over it all. The crosshair is on free floor, so
/// the first click can build.
pub const WELCOME: (Vec3, f32, f32) = (Vec3::new(37.5, 0.0, 16.5), -0.02, -0.12);

// ------------------------------------------------------------------ floors

/// A slab of floor: its corners on the ground plan, its height and how it is laid.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tile {
    pub lo: Vec2,
    pub hi: Vec2,
    pub y: f32,
    pub finish: Finish,
    /// quarter turns of its texture, and how light it is, so that no two neighbours look the same
    pub turns: u32,
    pub shade: f32,
}

/// Ground cells that are paved, besides the ones under a room: columns and rows, from the first to the last.
const PAVED: [(RangeInclusive<i32>, RangeInclusive<i32>); 7] = [
    // under the lobby
    (2..=6, 24..=26),
    // from there to the west gate
    (-5..=9, 22..=23),
    // the yard, and the paths round it to the data center
    (19..=57, 21..=37),
    // from the Garage's south gate to them
    (10..=13, 11..=26),
    (14..=18, 23..=26),
    // the lane between the Garage and the hall
    (21..=21, -1..=20),
    // in front of the bridge's trestles
    (56..=62, 6..=12),
];

/// Every slab of floor on the campus, indoors and out, one a cell.
pub fn tiles() -> Vec<Tile> {
    let c = campus();
    let mut out = Vec::new();
    let mut lay = |x: i32, z: i32, lo: Vec2, hi: Vec2, y: f32, finish: Finish| {
        let cell = Vec2::new(x as f32, z as f32) * CELL;
        let (lo, hi) = (cell.max(lo), (cell + CELL).min(hi));
        if lo.x < hi.x && lo.y < hi.y {
            let (turns, shade) = slab(x, z);
            out.push(Tile { lo, hi, y, finish, turns, shade });
        }
    };
    let cells = |lo: Vec2, hi: Vec2| {
        let (a, b) = ((lo / CELL).floor(), (hi / CELL).ceil());
        (a.y as i32..b.y as i32).flat_map(move |z| (a.x as i32..b.x as i32).map(move |x| (x, z)))
    };
    for r in c.rooms.iter().filter(|r| r.finish != Finish::Built) {
        let (lo, hi) = (Vec2::new(r.lo.x, r.lo.z) - WALL, Vec2::new(r.hi.x, r.hi.z) + WALL);
        for (x, z) in cells(lo, hi) {
            if r.area.id != "second-floor" {
                lay(x, z, lo, hi, r.lo.y, r.finish);
                continue;
            }
            // round the stairwell
            let south = r.lo.z + STAIRWELL;
            lay(x, z, lo.with_y(south), hi, r.lo.y, r.finish);
            lay(x, z, lo, Vec2::new(STAIRS_TOP - BAY, south), r.lo.y, r.finish);
            lay(x, z, lo.with_x(STAIRS_TOP), hi.with_y(south), r.lo.y, r.finish);
        }
    }
    let taken = |x: i32, z: i32| {
        let mid = (Vec2::new(x as f32, z as f32) + 0.5) * CELL;
        c.rooms.iter().any(|r| r.area.level == 0 && mid.x > r.lo.x - WALL && mid.x < r.hi.x + WALL && mid.y > r.lo.z - WALL && mid.y < r.hi.z + WALL)
    };
    let mut done = std::collections::HashSet::new();
    for (xs, zs) in PAVED {
        for z in zs {
            for x in xs.clone() {
                if !taken(x, z) && done.insert((x, z)) {
                    // a little lower, so that it never fights with a room's own floor at its edge
                    lay(x, z, Vec2::MIN, Vec2::MAX, -0.004, Finish::Concrete);
                }
            }
        }
    }
    out
}

/// Painted lines on the floors, between the grid and the aisles: corners in metres, and height.
pub fn painted_lines() -> Vec<(Vec2, Vec2, f32)> {
    let w = 0.12;
    let mut out = Vec::new();
    for a in AREAS {
        let (lo, hi) = (corner(a.x, a.row()), corner(a.x + a.width, a.row() + a.height - 1) + Vec3::Z * CELL);
        let (lo, hi, y) = (Vec2::new(lo.x, lo.z), Vec2::new(hi.x, hi.z), floor_of(a.level));
        out.extend([
            (lo - w, Vec2::new(hi.x + w, lo.y), y),
            (Vec2::new(lo.x - w, hi.y), hi + w, y),
            (Vec2::new(lo.x - w, lo.y), Vec2::new(lo.x, hi.y), y),
            (Vec2::new(hi.x, lo.y), Vec2::new(hi.x + w, hi.y), y),
        ]);
    }
    out
}

/// How a floor cell is laid.
fn slab(x: i32, y: i32) -> (u32, f32) {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 13;
    (h % 4, 0.86 + ((h >> 8) % 100) as f32 / 100.0 * 0.20)
}

/// Where the sunlight goes, how strong it is and its linear colour: mid-morning from the south-east,
/// so it comes in through the gates, the south windows and the skylights.
pub const SUN_TOWARD: Vec3 = Vec3::new(-0.62, -0.66, -0.43);
pub const SUN_LUX: f32 = 22_000.0;
pub const SUN_RGB: [f32; 3] = [1.0, 0.89, 0.74];
