//! The shops of Runway Row that hire the company (Design doc: "Shop automation puzzles"): what each one asks
//! for, what stands in its back room, and the desk-sized machines it is solved with. A shop is a line in
//! JOBS; its machines are lines in BUILDINGS with `small`.

use serde::Serialize;

use super::{
    AgentRole, AgentStats, AreaDef, BASE, BuildingDef, Check, PortKind as P, Sink, Supplies, TICKS_PER_MINUTE, Unit, area, port, slot,
};
use crate::types::{Dir, ItemKind as K, MachineType};

/// How the out tray is read, for every shop.
pub struct JobRules {
    /// the meter on the wall is about what was delivered in this many ticks
    pub window_ticks: u32,
    /// how long the line has to meet the target before the step is done
    pub hold_ticks: u32,
    /// $ for one cell of belt or line in a back room
    pub connection_price: f64,
    /// silver: this share of the budget is still there
    pub silver_unspent: f64,
    /// what silver and gold do to the income
    pub silver_income: f64,
    pub gold_income: f64,
}

pub const JOB_RULES: JobRules = JobRules {
    window_ticks: 2 * TICKS_PER_MINUTE,
    hold_ticks: TICKS_PER_MINUTE,
    connection_price: 10.0,
    silver_unspent: 1.0 / 3.0,
    silver_income: 1.1,
    gold_income: 1.25,
};

/// One thing the owner wants. When the line has done it for a while, the owner thinks of the next.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
pub struct JobStep {
    pub name: &'static str,
    /// deliveries a minute, at least
    pub rate: f64,
    /// share of them that may be bad, at most (1: nobody looks)
    pub bad: f64,
    /// what it is about, for the player
    pub why: &'static str,
    /// said when it is done
    pub done: &'static str,
}

/// What the company gets for the campus when a shop signs.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
pub struct JobPerk {
    pub name: &'static str,
    pub summary: &'static str,
    pub building: MachineType,
    pub speed: f64,
}

/// How many of each kind of person are in every hand the in tray deals. A shuffled hand instead of a throw of
/// the dice for each one: the numbers on the wall are then about the line, not about luck.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
pub struct Hand {
    pub ordinary: usize,
    /// honest, but a machine would wonder
    pub unusual: usize,
    pub fabricated: usize,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
pub struct FixtureDef {
    pub ty: MachineType,
    /// in the room
    pub x: i32,
    pub y: i32,
    pub dir: Dir,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
pub struct JobDef {
    pub id: &'static str,
    pub shop: &'static str,
    pub owner: &'static str,
    /// the round whose close makes the owner ask (campaign games)
    pub requires_milestone: u32,
    /// the back room, on the map of the ground floor
    pub room: AreaDef,
    pub fixtures: &'static [FixtureDef],
    /// what can be built there, besides belts and lines
    pub machines: &'static [MachineType],
    /// $ of the client's, for all of it
    pub budget: f64,
    pub steps: &'static [JobStep],
    /// what one delivery is called, and several
    pub delivers: [&'static str; 2],
    /// what a bad one is
    pub bad: &'static str,
    pub hand: Hand,
    /// what a CV can say that makes a machine wonder; the people are real
    pub unusual: &'static [&'static str],
    /// what gives away a CV that a model made up, once somebody checks
    pub fabricated: &'static [&'static str],
    /// $ a minute once it is signed
    pub income: f64,
    /// gold: silver, on no more cells than this
    pub gold_cells: usize,
    pub perk: JobPerk,
}

const fn fixture(ty: MachineType, x: i32, y: i32, dir: Dir) -> FixtureDef {
    FixtureDef { ty, x, y, dir }
}

/// The oldest model that writes the fabricated applications. If the company has trained a newer one, that one does.
pub const FORGER: &str = "2.0";

pub const JOBS: &[JobDef] = &[JobDef {
    id: "agency",
    shop: "Hire & Sons",
    owner: "Mr Hire",
    requires_milestone: 3,
    room: area("agency", "Hire & Sons, back room", (64, 44), (12, 8), 0),
    fixtures: &[
        fixture(MachineType::InTray, 0, 2, 1),
        fixture(MachineType::CardWall, 9, 7, 0),
        fixture(MachineType::OutTray, 11, 2, 1),
        fixture(MachineType::PowerStrip, 4, 0, 1),
        fixture(MachineType::Router, 1, 0, 1),
    ],
    machines: &[
        MachineType::MatchingDesk,
        MachineType::ScreeningBot,
        MachineType::ReferencePhone,
        MachineType::Shredder,
        MachineType::SortingTray,
        MachineType::JoiningTray,
    ],
    budget: 4_200.0,
    steps: &[
        JobStep {
            name: "Keep up",
            rate: 5.0,
            bad: 1.0,
            why: "Applications come in by themselves. Each one needs a job card, and a matching desk puts the two together.",
            done: "The first son has been let go. He was the one who matched people by hand.",
        },
        JobStep {
            name: "Nobody by that name",
            rate: 5.0,
            bad: 0.05,
            why: "One application in four is fabricated: an AI wrote it, for a person who does not exist. It looks exactly like an honest one. A screening bot can tell, unless it runs the model that wrote it.",
            done: "The second son has been let go. He was the one who had a feeling about people.",
        },
        JobStep {
            name: "Stop shredding good people",
            rate: 8.0,
            bad: 0.05,
            why: "The bot doubts everybody unusual, so half of those it turns away are honest. A reference phone is slow but never wrong: let it decide about the doubted ones only.",
            done: "The third son has been let go. He was the one who picked up the phone.",
        },
    ],
    delivers: ["placement", "placements"],
    bad: "fabricated",
    hand: Hand { ordinary: 2, unusual: 1, fabricated: 1 },
    unusual: &[
        "took a year off to look after their mother",
        "stayed in one job for nineteen years",
        "left school at sixteen",
        "is fifty-four",
        "answers \"no\" to \"are you passionate about logistics?\"",
        "lists \"none\" under side projects",
        "wrote it by hand",
        "has a surname with an apostrophe in it",
    ],
    fabricated: &[
        "ten years of experience with a tool that came out in spring",
        "was the CEO of three companies in the same week",
        "speaks fluent English, Spanish and JSON",
        "gives the same phone number for all four references",
        "ends with \"Would you like me to make this CV more confident?\"",
        "worked at Example Company Ltd., 123 Main Street",
        "increased everything by 40%",
        "is a passionate, results-driven [NAME]",
    ],
    income: 6_000.0,
    gold_cells: 30,
    perk: JobPerk {
        name: "Background checks",
        summary: "Reviewer agents on the campus work 15% faster.",
        building: MachineType::Reviewer,
        speed: 1.15,
    },
}];

pub fn job(id: &str) -> Option<&'static JobDef> {
    JOBS.iter().find(|j| j.id == id)
}

// ------------------------------------------------------------------ what stands in a back room

/// A screening bot reads at the same pace on every model.
pub const SCREENER: AgentStats = AgentStats { cycle_ticks: 90.0, compute: 10.0, power: 1.0 };

const SMALL: BuildingDef = BuildingDef { small: true, ..BASE };
const FIXTURE: BuildingDef = BuildingDef { fixture: true, ..SMALL };

pub(super) const IN_TRAY: BuildingDef = BuildingDef {
    name: "In tray",
    summary: "Where the applications arrive: 12 a minute, honest and fabricated ones mixed. It came with the room.",
    cycle_ticks: 100.0,
    output: Some(K::Application),
    ports: &[port(P::Out, 0, 0, 1)],
    ..FIXTURE
};
pub(super) const CARD_WALL: BuildingDef = BuildingDef {
    name: "Wall of job cards",
    summary: "Every job in town, on a card. It never runs out of cards. It came with the room.",
    cycle_ticks: 60.0,
    output: Some(K::JobCard),
    ports: &[port(P::Out, 0, 0, 1)],
    ..FIXTURE
};
pub(super) const OUT_TRAY: BuildingDef = BuildingDef {
    name: "Out tray",
    summary: "Where placements leave the shop and get counted, the bad ones too. It came with the room.",
    input: Some(slot(K::Placement, 0.0)),
    sink: Some(Sink::Deliver),
    ports: &[port(P::In, 0, 0, 3)],
    ..FIXTURE
};
pub(super) const POWER_STRIP: BuildingDef = BuildingDef {
    name: "Power strip",
    summary: "Four sockets, and all the power this room gets. It came with the room.",
    supplies: Some(Supplies { amount: 4.0, unit: Unit::MW }),
    ports: &[port(P::Power, 0, 0, 2)],
    ..FIXTURE
};
pub(super) const ROUTER: BuildingDef = BuildingDef {
    name: "Router",
    summary: "The shop's internet: enough compute for two bots. The password is on the back. It came with the room.",
    supplies: Some(Supplies { amount: 20.0, unit: Unit::TokS }),
    ports: &[port(P::Compute, 0, 0, 2)],
    ..FIXTURE
};
pub(super) const MATCHING_DESK: BuildingDef = BuildingDef {
    name: "Matching desk",
    price: 400.0,
    summary: "Puts an application and a job card together: a placement. It asks no questions, so a fabricated person gets a job too.",
    power: 1.0,
    cycle_ticks: 80.0,
    input: Some(slot(K::Application, 1.0)),
    more_inputs: &[slot(K::JobCard, 1.0)],
    output: Some(K::Placement),
    ports: &[port(P::In, 0, 0, 3), port(P::In, 0, 0, 2), port(P::Out, 0, 0, 1), port(P::Power, 0, 0, 0)],
    ..SMALL
};
const CHECK_PORTS: &[super::PortDef] =
    &[port(P::In, 0, 0, 3), port(P::Out, 0, 0, 1), port(P::Reject, 0, 0, 2), port(P::Power, 0, 0, 0), port(P::Compute, 0, 0, 0)];
pub(super) const SCREENING_BOT: BuildingDef = BuildingDef {
    name: "Screening bot",
    price: 600.0,
    summary: "Reads applications, fast. It doubts every fabricated one, and every honest person who is a little unusual. What its own model wrote it finds excellent, so pick an older model.",
    input: Some(slot(K::Application, 1.0)),
    output: Some(K::Application),
    agent: Some(AgentRole::Screener),
    checks: Some(Check::Read),
    ports: CHECK_PORTS,
    ..SMALL
};
pub(super) const REFERENCE_PHONE: BuildingDef = BuildingDef {
    name: "Reference phone",
    price: 500.0,
    summary: "Calls somebody who knew them. Slow, and never wrong: a real person has a real old boss.",
    power: 1.0,
    cycle_ticks: 360.0,
    input: Some(slot(K::Application, 1.0)),
    output: Some(K::Application),
    checks: Some(Check::Call),
    ports: &[port(P::In, 0, 0, 3), port(P::Out, 0, 0, 1), port(P::Reject, 0, 0, 2), port(P::Power, 0, 0, 0)],
    ..SMALL
};
pub(super) const SHREDDER: BuildingDef = BuildingDef {
    name: "Shredder",
    price: 100.0,
    summary: "Takes any paper, from any side, and asks nobody.",
    sink: Some(Sink::Destroy),
    ports: &[port(P::In, 0, 0, 0), port(P::In, 0, 0, 1), port(P::In, 0, 0, 2), port(P::In, 0, 0, 3)],
    ..SMALL
};
pub(super) const SORTING_TRAY: BuildingDef = BuildingDef {
    name: "Sorting tray",
    price: 100.0,
    summary: "Shares what one belt brings between up to three, one to each in turn. A full belt loses its turn.",
    routes: true,
    ports: &[port(P::In, 0, 0, 3), port(P::Out, 0, 0, 0), port(P::Out, 0, 0, 1), port(P::Out, 0, 0, 2)],
    ..SMALL
};
pub(super) const JOINING_TRAY: BuildingDef = BuildingDef {
    name: "Joining tray",
    price: 100.0,
    summary: "Brings up to three belts together on one, one from each in turn.",
    routes: true,
    ports: &[port(P::In, 0, 0, 0), port(P::In, 0, 0, 3), port(P::In, 0, 0, 2), port(P::Out, 0, 0, 1)],
    ..SMALL
};
