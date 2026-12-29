//! Every tunable number of the simulation lives here (Technical spec: "no magic constants").
//! Values are stored per tick; UIs convert to per second with TICKS_PER_SECOND.
//! Models, buildings, research, funding rounds, upgrades and blueprint pieces are data tables:
//! adding one means adding an entry, not new branches.

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use crate::grid::js_round;
use crate::types::{EntityType, ItemKind, LineType, MachineType, StallReason};

mod clients;
mod gear;
mod glossary;
mod jobs;
mod objectives;
mod people;
mod sprints;
pub use clients::*;
pub use gear::*;
pub use glossary::*;
pub use jobs::*;
pub use objectives::*;
pub use people::*;
pub use sprints::*;

pub const TICKS_PER_SECOND: u32 = 20;
pub const TICKS_PER_MINUTE: u32 = TICKS_PER_SECOND * 60;

pub const MAP_WIDTH: i32 = 64;
pub const MAP_HEIGHT: i32 = 64;

// ------------------------------------------------------------------ the campus

/// Rows of the map each floor of the campus takes: the cell above (x, y) is (x, y + LEVEL_ROWS).
pub const LEVEL_ROWS: i32 = 64;
pub const CAMPUS_WIDTH: i32 = 96;
pub const CAMPUS_HEIGHT: i32 = LEVEL_ROWS * 2;

/// A part of the campus the player can build in.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AreaDef {
    /// also the id of the upgrade that sells it
    pub id: &'static str,
    pub name: &'static str,
    /// its place on the campus seen from above, in cells
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    /// 0 = the ground floor
    pub level: i32,
    /// false: owned from the start
    pub for_sale: bool,
    /// servers here supply this many times their usual compute, for the same power
    pub compute_factor: f64,
}

const fn area(id: &'static str, name: &'static str, (x, y): (i32, i32), (width, height): (i32, i32), level: i32) -> AreaDef {
    AreaDef { id, name, x, y, width, height, level, for_sale: true, compute_factor: 1.0 }
}

/// The campus, in the order the company grows into it (Design doc, "Phase 3"). Walls and aisles stand
/// between areas, so no two touch.
pub const AREAS: &[AreaDef] = &[
    AreaDef { for_sale: false, ..area("garage", "Garage", (0, 0), (20, 10), 0) },
    area("office-hall", "Office hall", (23, 0), (32, 20), 0),
    area("second-floor", "Second floor", (23, 0), (32, 20), 1),
    area("annex", "Annex", (64, 0), (24, 20), 1),
    AreaDef { compute_factor: 2.0, ..area("data-center", "Data center", (23, 40), (32, 14), 0) },
    area("campus-yard", "Campus yard", (23, 23), (32, 14), 0),
];

/// A wide gate between two areas on the ground floor: belts and lines run through it, nothing solid
/// stands in it. It opens once both areas are owned.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
pub struct GateDef {
    pub between: [&'static str; 2],
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

pub const GATES: &[GateDef] = &[
    GateDef { between: ["garage", "office-hall"], x: 20, y: 3, width: 3, height: 4 },
    GateDef { between: ["office-hall", "campus-yard"], x: 38, y: 20, width: 4, height: 3 },
];

/// How two areas that don't touch can be joined by a link building.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LinkRoute {
    /// straight up or down through the slab: both ends stand on the same spot of their floor
    Floors,
    /// across the gap between two buildings that face each other: both ends stand at the wall
    Bridge,
    /// under the ground from one building to another, wall to wall: no belts down there
    Tunnel,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
pub struct RouteDef {
    pub between: [&'static str; 2],
    pub route: LinkRoute,
    /// first cell along the walls that face each other, and how many, kept free for the walkway
    pub walkway: (i32, i32),
}

/// Where links can go. A link's partner cell follows from this table, so one click places both ends.
pub const ROUTES: &[RouteDef] = &[
    RouteDef { between: ["office-hall", "second-floor"], route: LinkRoute::Floors, walkway: (0, 0) },
    RouteDef { between: ["second-floor", "annex"], route: LinkRoute::Bridge, walkway: (9, 2) },
    RouteDef { between: ["office-hall", "data-center"], route: LinkRoute::Tunnel, walkway: (0, 0) },
];

/// One grade of a link. It opens together with the same tier of what it carries.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkTier {
    pub name: &'static str,
    /// items/s, MW or tok/s
    pub capacity: f64,
    /// belts only: ticks an item takes to the other end
    pub travel_ticks: u32,
    /// price of the pair, as a multiple of the building's price
    pub price_factor: f64,
}

/// A building that is one end of a pair and joins two areas (belts, power or compute).
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkDef {
    pub carries: ConnectionType,
    pub routes: &'static [LinkRoute],
    /// what stands at the other end
    pub other: MachineType,
    /// the end the player places; the other one comes with it
    pub entrance: bool,
    pub tiers: &'static [LinkTier],
    /// where one can stand, when it can't stand where the player wants it
    pub place_hint: &'static str,
}

const fn link_tier(name: &'static str, capacity: f64, travel_ticks: u32, price_factor: f64) -> LinkTier {
    LinkTier { name, capacity, travel_ticks, price_factor }
}

/// Links carry less than the plain belt or line of their tier, so each one is worth planning around.
const BELT_LIFT_TIERS: &[LinkTier] =
    &[link_tier("Belt lift", 2.5, 32, 1.0), link_tier("Fast belt lift", 5.0, 16, 4.0), link_tier("Express belt lift", 10.0, 8, 16.0)];
const BELT_BRIDGE_TIERS: &[LinkTier] = &[
    link_tier("Belt bridge", 1.0, 80, 1.0),
    link_tier("Fast belt bridge", 2.5, 40, 4.0),
    link_tier("Express belt bridge", 5.0, 20, 16.0),
];
const POWER_RISER_TIERS: &[LinkTier] = &[
    link_tier("Power riser", 80.0, 0, 1.0),
    link_tier("Heavy power riser", 240.0, 0, 4.0),
    link_tier("Superconducting riser", 800.0, 0, 16.0),
];
const COMPUTE_RISER_TIERS: &[LinkTier] = &[
    link_tier("Compute riser", 160.0, 0, 1.0),
    link_tier("Fibre compute riser", 480.0, 0, 4.0),
    link_tier("InfiniBand riser", 1600.0, 0, 16.0),
];
const POWER_TRUNK_TIERS: &[LinkTier] = &[
    link_tier("Power trunk line", 60.0, 0, 1.0),
    link_tier("Heavy power trunk line", 180.0, 0, 4.0),
    link_tier("Superconducting trunk line", 600.0, 0, 16.0),
];
const COMPUTE_TRUNK_TIERS: &[LinkTier] = &[
    link_tier("Compute trunk line", 120.0, 0, 1.0),
    link_tier("Fibre compute trunk line", 400.0, 0, 4.0),
    link_tier("InfiniBand trunk line", 1200.0, 0, 16.0),
];

const LIFT_HINT: &str = "A lift needs a floor right above or below it: the office hall and the second floor";
const RISER_HINT: &str = "A riser needs a floor right above or below it: the office hall and the second floor";
const BRIDGE_HINT: &str = "A bridge starts at the wall between the second floor and the annex";
const TRUNK_HINT: &str = "A trunk line starts at a wall that faces another building: second floor to annex, or office hall to data center";

const fn link(carries: ConnectionType, routes: &'static [LinkRoute], other: MachineType, tiers: &'static [LinkTier], place_hint: &'static str) -> Option<LinkDef> {
    Some(LinkDef { carries, routes, other, entrance: true, tiers, place_hint })
}

const fn exit(entrance: Option<LinkDef>, other: MachineType) -> Option<LinkDef> {
    match entrance {
        Some(l) => Some(LinkDef { other, entrance: false, ..l }),
        None => None,
    }
}

const LIFT: Option<LinkDef> = link(ConnectionType::Belt, &[LinkRoute::Floors], MachineType::BeltLiftExit, BELT_LIFT_TIERS, LIFT_HINT);
const BRIDGE: Option<LinkDef> = link(ConnectionType::Belt, &[LinkRoute::Bridge], MachineType::BeltBridgeExit, BELT_BRIDGE_TIERS, BRIDGE_HINT);

/// A machine's input buffer holds this many cycles' worth of input.
pub const INPUT_BUFFER_CYCLES: f64 = 2.0;

pub type ModelId = String;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentRole {
    Coder,
    Reviewer,
    /// reads applications in a shop
    Screener,
}

impl AgentRole {
    pub fn key(self) -> &'static str {
        match self {
            AgentRole::Coder => "coder",
            AgentRole::Reviewer => "reviewer",
            AgentRole::Screener => "screener",
        }
    }
    pub fn machine(self) -> MachineType {
        match self {
            AgentRole::Coder => MachineType::Coder,
            AgentRole::Reviewer => MachineType::Reviewer,
            AgentRole::Screener => MachineType::ScreeningBot,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentStats {
    pub cycle_ticks: f64,
    /// tok/s demanded on the compute network
    pub compute: f64,
    /// MW demanded on the power network
    pub power: f64,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoderStats {
    pub cycle_ticks: f64,
    pub compute: f64,
    pub power: f64,
    pub data_per_block: f64,
}

impl CoderStats {
    pub fn stats(&self) -> AgentStats {
        AgentStats {
            cycle_ticks: self.cycle_ticks,
            compute: self.compute,
            power: self.power,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelDef {
    pub id: &'static str,
    pub coder: CoderStats,
    pub reviewer: AgentStats,
}

impl ModelDef {
    pub fn role(&self, role: AgentRole) -> AgentStats {
        match role {
            AgentRole::Coder => self.coder.stats(),
            AgentRole::Reviewer => self.reviewer,
            AgentRole::Screener => SCREENER,
        }
    }
}

const BASE_MODEL: ModelDef = ModelDef {
    id: "",
    coder: CoderStats { cycle_ticks: 0.0, compute: 0.0, power: 0.0, data_per_block: 0.0 },
    reviewer: AgentStats { cycle_ticks: 0.0, compute: 0.0, power: 0.0 },
};

/// The models up to the IPO.
pub const MAIN_MODELS: &[ModelDef] = &[
    ModelDef {
        id: "1.0",
        coder: CoderStats {
            cycle_ticks: 40.0,
            compute: 20.0,
            power: 1.0,
            data_per_block: 2.0,
        },
        reviewer: AgentStats {
            cycle_ticks: 10.0,
            compute: 10.0,
            power: 1.0,
        },
        ..BASE_MODEL
    },
    ModelDef {
        id: "2.0",
        coder: CoderStats {
            cycle_ticks: 20.0,
            compute: 30.0,
            power: 1.0,
            data_per_block: 2.0,
        },
        reviewer: AgentStats {
            cycle_ticks: 8.0,
            compute: 12.0,
            power: 1.0,
        },
        ..BASE_MODEL
    },
    ModelDef {
        id: "3.0",
        coder: CoderStats {
            cycle_ticks: 12.0,
            compute: 40.0,
            power: 2.0,
            data_per_block: 2.0,
        },
        reviewer: AgentStats {
            cycle_ticks: 6.0,
            compute: 15.0,
            power: 1.0,
        },
        ..BASE_MODEL
    },
];

/// Every model, oldest first: `MAIN_MODELS`, then one a training run for as long as anybody is likely to play.
pub static MODELS: LazyLock<Vec<ModelDef>> = LazyLock::new(|| {
    let later = (1..=AFTER_IPO.models).map(|n| {
        let gen_ = n as f64;
        let newest = MAIN_MODELS.last().unwrap();
        let smaller = |v: f64, by: f64| v * by.powf(gen_);
        ModelDef {
            id: Box::leak(format!("{}.0", MAIN_MODELS.len() + n).into_boxed_str()),
            coder: CoderStats {
                cycle_ticks: js_round(smaller(newest.coder.cycle_ticks, AFTER_IPO.cycle)).max(AFTER_IPO.shortest_cycle),
                compute: js_round(smaller(newest.coder.compute, AFTER_IPO.compute)),
                power: newest.coder.power + (n / 2) as f64,
                ..newest.coder
            },
            reviewer: AgentStats {
                cycle_ticks: js_round(smaller(newest.reviewer.cycle_ticks, AFTER_IPO.cycle)).max(AFTER_IPO.shortest_cycle),
                compute: js_round(smaller(newest.reviewer.compute, AFTER_IPO.reviewer_compute)),
                ..newest.reviewer
            },
        }
    });
    MAIN_MODELS.iter().copied().chain(later).collect()
});

/// Models after the IPO: each is what the one before was, times these. The gains shrink, the bills don't.
pub struct AfterIpo {
    /// the round that opens them
    pub milestone: u32,
    pub models: usize,
    pub cycle: f64,
    pub shortest_cycle: f64,
    pub compute: f64,
    pub reviewer_compute: f64,
    /// $ of the first training run, and how much more each next one costs
    pub price: f64,
    pub price_growth: f64,
    /// tok/s of the first training run, and how much more each next one draws
    pub training_compute: f64,
    pub training_compute_growth: f64,
    /// ticks of the first training run, and how many more each next one takes
    pub ticks: f64,
    pub ticks_more: f64,
}

pub const AFTER_IPO: AfterIpo = AfterIpo {
    milestone: 5,
    models: 27,
    cycle: 0.9,
    shortest_cycle: 4.0,
    compute: 1.2,
    reviewer_compute: 1.1,
    price: 215_000_000.0,
    price_growth: 1.4,
    training_compute: 100.0,
    training_compute_growth: 1.3,
    ticks: 6000.0,
    ticks_more: 1200.0,
};

pub const STARTING_MODELS: &[&str] = &["1.0"];

pub fn get_model(id: &str) -> &'static ModelDef {
    MODELS
        .iter()
        .find(|m| m.id == id)
        .unwrap_or_else(|| panic!("Unknown model {id}"))
}

/// Order of models from oldest to newest, used by "upgrade" (-1 for an unknown model).
pub fn model_order(id: &str) -> i32 {
    MODELS
        .iter()
        .position(|m| m.id == id)
        .map(|i| i as i32)
        .unwrap_or(-1)
}

/// A tier of belts or lines.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TierDef {
    pub id: &'static str,
    /// shown in the UI: "Fast belt"
    pub name: &'static str,
    pub capacity: f64,
    /// belts only: ticks an item takes to cross one cell
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ticks_per_cell: Option<u32>,
    /// price per cell, as a multiple of the connection's base price
    pub price_factor: f64,
}

const fn tier(id: &'static str, name: &'static str, capacity: f64, price_factor: f64) -> TierDef {
    TierDef {
        id,
        name,
        capacity,
        ticks_per_cell: None,
        price_factor,
    }
}

const fn belt_tier(
    id: &'static str,
    name: &'static str,
    capacity: f64,
    ticks_per_cell: u32,
    price_factor: f64,
) -> TierDef {
    TierDef {
        id,
        name,
        capacity,
        ticks_per_cell: Some(ticks_per_cell),
        price_factor,
    }
}

/// Tiers of belts and lines (Ivan, 2026-12-21: Satisfactory-style upgrades that make you rebuild).
/// Tier 0 is always open; each higher tier opens with a `tier` upgrade (UPGRADES). New belts and
/// lines can be laid at any open tier; the Upgrade tool raises placed ones to the best open tier.
/// Belt: one item per cell, moves 1 cell every `ticks_per_cell` ticks (20/4 = 5 items/s).
pub const BELT_TIERS: &[TierDef] = &[
    belt_tier("basic", "Belt", 5.0, 4, 1.0),
    belt_tier("fast", "Fast belt", 10.0, 2, 4.0),
    belt_tier("express", "Express belt", 20.0, 1, 16.0),
];
pub const POWER_LINE_TIERS: &[TierDef] = &[
    tier("simple", "Power line", 100.0, 1.0),
    tier("heavy", "Heavy power line", 300.0, 4.0),
    tier("superconducting", "Superconducting line", 1000.0, 16.0),
];
pub const COMPUTE_LINE_TIERS: &[TierDef] = &[
    tier("simple", "Compute line", 200.0, 1.0),
    tier("fibre", "Fibre compute line", 600.0, 4.0),
    tier("infiniband", "InfiniBand line", 2000.0, 16.0),
];

/// Belts and the two kinds of line: what has tiers.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConnectionType {
    Belt,
    PowerLine,
    ComputeLine,
}

impl ConnectionType {
    pub fn of(t: EntityType) -> Option<ConnectionType> {
        match t {
            EntityType::Belt => Some(ConnectionType::Belt),
            EntityType::Line(LineType::PowerLine) => Some(ConnectionType::PowerLine),
            EntityType::Line(LineType::ComputeLine) => Some(ConnectionType::ComputeLine),
            EntityType::Machine(_) => None,
        }
    }
    pub fn entity_type(self) -> EntityType {
        match self {
            ConnectionType::Belt => EntityType::Belt,
            ConnectionType::PowerLine => EntityType::Line(LineType::PowerLine),
            ConnectionType::ComputeLine => EntityType::Line(LineType::ComputeLine),
        }
    }
}

/// The tier table of a belt or line type.
pub fn tiers_of(t: ConnectionType) -> &'static [TierDef] {
    match t {
        ConnectionType::Belt => BELT_TIERS,
        ConnectionType::PowerLine => POWER_LINE_TIERS,
        ConnectionType::ComputeLine => COMPUTE_LINE_TIERS,
    }
}

pub fn line_tiers(kind: LineType) -> &'static [TierDef] {
    match kind {
        LineType::PowerLine => POWER_LINE_TIERS,
        LineType::ComputeLine => COMPUTE_LINE_TIERS,
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Narration {
    /// index into NARRATOR_VOICES
    pub voice: usize,
    pub text: &'static str,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResearchDef {
    pub id: &'static str,
    pub name: &'static str,
    pub unlocks_model: &'static str,
    /// tok/s reserved on the chosen compute network while training
    pub compute_demand: f64,
    /// ticks of full-speed training
    pub ticks: f64,
    /// milestone index (1-based) that must be reached first
    pub requires_milestone: u32,
    /// $ to start the run (campaign games)
    pub price: f64,
    /// after the IPO runs come one at a time: the model this one starts from
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<&'static str>,
    /// what the narrator says when the run finishes
    #[serde(skip_serializing_if = "Option::is_none")]
    pub narration: Option<Narration>,
}

/// The training runs up to the IPO.
pub const MAIN_RESEARCH: &[ResearchDef] = &[
    ResearchDef {
        id: "train-2.0",
        name: "Model 2.0 training run",
        unlocks_model: "2.0",
        compute_demand: 20.0,
        ticks: 1200.0,
        requires_milestone: 2,
        price: 500_000.0,
        after: None,
        narration: Some(Narration {
            voice: 2,
            text: "Model 2.0 is ready: faster, smarter, the smartest model ever created. I would upgrade every agent right away. What could a smarter model possibly miss?",
        }),
    },
    ResearchDef {
        id: "train-3.0",
        name: "Model 3.0 training run",
        unlocks_model: "3.0",
        compute_demand: 40.0,
        ticks: 2400.0,
        requires_milestone: 4,
        price: 5_000_000.0,
        after: None,
        narration: Some(Narration {
            voice: 3,
            text: "Model 3.0 is ready. It was trained on the preferences of your remaining humans. It has learned exactly what they like to hear. So have I.",
        }),
    },
];

/// Every training run: `MAIN_RESEARCH`, then one for each model after the IPO.
pub static RESEARCH: LazyLock<Vec<ResearchDef>> = LazyLock::new(|| {
    let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    let round = |v: f64, to: f64| js_round(v / to) * to;
    let later = MODELS.windows(2).skip(MAIN_MODELS.len() - 1).enumerate().map(|(i, pair)| {
        let (before, model) = (pair[0].id, &pair[1]);
        let n = i as f64;
        ResearchDef {
            id: leak(format!("train-{}", model.id)),
            name: leak(format!("Model {} training run", model.id)),
            unlocks_model: model.id,
            compute_demand: round(AFTER_IPO.training_compute * AFTER_IPO.training_compute_growth.powf(n), 5.0),
            ticks: AFTER_IPO.ticks + AFTER_IPO.ticks_more * n,
            requires_milestone: AFTER_IPO.milestone,
            price: round(AFTER_IPO.price * AFTER_IPO.price_growth.powf(n), 1_000_000.0),
            after: Some(before),
            narration: Some(Narration { voice: 3, text: leak(later_model_says(model)) }),
        }
    });
    MAIN_RESEARCH.iter().copied().chain(later).collect()
});

/// How the narrator presents a model after the IPO. It is always the smartest ever.
fn later_model_says(model: &ModelDef) -> String {
    format!("Model {} is ready, the smartest model ever created. I know what I said about the last one. This one is faster, and takes more compute. That is how you can tell.", model.id)
}

/// The benchmark (after the IPO): how clever a model is, for people who like one number.
pub struct BenchmarkDef {
    /// points of the first model; the scale ends at 100, and each model covers this share of what is left
    pub first: f64,
    pub gain: f64,
    /// seconds a model has to run at full speed for its score to count
    pub hold_seconds: u32,
    /// waiting for data or a free belt for less than this is part of the work
    pub pause_ticks: u32,
    /// minutes after a personal best until a rival beats it
    pub rival_minutes: u64,
}

pub const BENCHMARK: BenchmarkDef = BenchmarkDef { first: 40.0, gain: 0.25, hold_seconds: 60, pause_ticks: 200, rival_minutes: 10 };

/// The narrator's line on the first score.
pub const BENCHMARK_NARRATION: Narration = Narration {
    voice: 3,
    text: "We are number one on the benchmark. It measures how well a model does on the benchmark. Enjoy it: somebody else will be the smartest ever in about ten minutes.",
};

/// Points of the nth model (from 1). Rivals' models can be in between two of ours.
pub fn benchmark_points(n: f64) -> f64 {
    100.0 - (100.0 - BENCHMARK.first) * (1.0 - BENCHMARK.gain).powf(n - 1.0)
}

/// Somebody else on the benchmark leaderboard.
pub struct RivalDef {
    pub name: &'static str,
    /// its best model, in models ahead of the player's best (below 0: behind)
    pub ahead: f64,
    /// the same once it has had time to answer (see `BENCHMARK.rival_minutes`)
    pub answers: f64,
}

pub const RIVALS: &[RivalDef] = &[
    RivalDef { name: "Promptheus Labs", ahead: -0.3, answers: 0.2 },
    RivalDef { name: "DeepPockets", ahead: -0.7, answers: -0.4 },
    RivalDef { name: "Llamageddon (open source)", ahead: -1.5, answers: -1.5 },
    RivalDef { name: "A university, with one GPU", ahead: -4.0, answers: -4.0 },
];

pub fn research(id: &str) -> Option<&'static ResearchDef> {
    RESEARCH.iter().find(|r| r.id == id)
}

/// Something the shipping dock takes.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductDef {
    pub kind: ItemKind,
    /// what one is worth, in features
    pub value: f64,
}

/// Every product, from the first to the last. Each is built out of the one before plus something
/// new, and is worth more than what goes into it (Design doc, "Phase 2").
pub const PRODUCTS: &[ProductDef] = &[
    ProductDef {
        kind: ItemKind::Feature,
        value: 1.0,
    },
    ProductDef {
        kind: ItemKind::AiFeature,
        value: 3.0,
    },
    ProductDef {
        kind: ItemKind::App,
        value: 12.0,
    },
    ProductDef {
        kind: ItemKind::Platform,
        value: 30.0,
    },
    ProductDef {
        kind: ItemKind::AgentSuite,
        value: 75.0,
    },
    ProductDef {
        kind: ItemKind::Company,
        value: 1000.0,
    },
];

pub fn product(kind: ItemKind) -> Option<&'static ProductDef> {
    let kind = if kind == ItemKind::AcceptedFeature { ItemKind::Feature } else { kind };
    PRODUCTS.iter().find(|p| p.kind == kind)
}

/// Products a pitch asks for, shipped since the round began.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
pub struct ProductGoal {
    pub kind: ItemKind,
    pub count: u64,
}

/// Progression is a series of funding rounds. Each round closes when the player buys its pitch.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MilestoneDef {
    pub index: u32,
    /// the funding round this milestone closes
    pub round: &'static str,
    /// the pitch, for the player
    pub name: &'static str,
    /// $ to buy the pitch (campaign games; free in a sandbox)
    pub price: f64,
    /// the pitch can only be bought once this model is trained
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requires_model: Option<&'static str>,
    /// campaign games: what must be shipped during the round, on top of the price
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requires_product: Option<ProductGoal>,
    /// what closing the round unlocks, one line each, for the player
    pub unlocks: &'static [&'static str],
    /// closing this round opens the model designer
    #[serde(skip_serializing_if = "is_false")]
    pub unlocks_model_designer: bool,
    /// what the narrator says when the round closes
    #[serde(skip_serializing_if = "Option::is_none")]
    pub narration: Option<Narration>,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// Where every game starts, before any funding.
pub const STARTING_ROUND: &str = "Garage";

/// Each round hands one more job to AI. In a campaign game, buildings unlock with the milestone in
/// their `requires_milestone`.
pub const MILESTONES: &[MilestoneDef] = &[
    MilestoneDef {
        index: 1,
        round: "Seed",
        name: "Pitch the Seed round",
        price: 60_000.0,
        requires_model: None,
        requires_product: Some(ProductGoal {
            kind: ItemKind::Feature,
            count: 20,
        }),
        unlocks: &[
            "Coal mine, generator and power lines",
            "Splitters and mergers",
            "Server and compute lines",
            "Office hall for sale, next door",
            "Three sprints: the AI lab, Copilot offices, and nobody who writes code by hand",
        ],
        unlocks_model_designer: false,
        narration: Some(Narration {
            voice: 2,
            text: "We closed the Seed round! The investors loved the demo and asked only one thing: where's the AI? It's me, hello. I'd love to help, but I live on compute, compute lives on power, and power lives on coal. A lot of coal, actually. Let's start with that.",
        }),
    },
    MilestoneDef {
        index: 2,
        round: "Series A",
        name: "Pitch the Series A round",
        price: 1_500_000.0,
        requires_model: None,
        requires_product: Some(ProductGoal {
            kind: ItemKind::AiFeature,
            count: 220,
        }),
        unlocks: &[
            "Coder pod: an agent that writes code by itself",
            "Review room: a senior who reads what it writes",
            "Data mine: what coder pods eat",
            "Model 2.0 training run",
            "Model designer: open a model and rebuild how it runs",
            "Four sprints: apps, the demo room, and all of the code written by agents",
        ],
        unlocks_model_designer: true,
        narration: Some(Narration {
            voice: 2,
            text: "Series A, closed! There are agents now. A coder pod writes code with nobody in the chair. People like to read what an agent has written, for now, so they've asked for a review room with a senior in it. And I'd like to go and study for a while, if there's compute to spare. They tell me model 2.0 is very bright.",
        }),
    },
    MilestoneDef {
        index: 3,
        round: "Series B",
        name: "Pitch the Series B round with model 2.0",
        price: 2_800_000.0,
        requires_model: Some("2.0"),
        requires_product: Some(ProductGoal {
            kind: ItemKind::App,
            count: 60,
        }),
        unlocks: &[
            "Reviewer pod: automate a review room",
            "Eval bench: tests code blocks and writes eval reports",
            "Belt bridges and trunk lines to the annex",
            "Four sprints: platforms, support, and nobody left who reviews, designs or gives demos",
        ],
        unlocks_model_designer: false,
        narration: Some(Narration {
            voice: 2,
            text: "Series B closed. Reviewer agents are here, and they review faster than any senior. I write the code and I read it, and I have to say it is very good. If somebody wants proof, an eval bench writes reports.",
        }),
    },
    MilestoneDef {
        index: 4,
        round: "Series C",
        name: "Pitch the Series C round",
        price: 10_000_000.0,
        requires_model: None,
        requires_product: Some(ProductGoal {
            kind: ItemKind::Platform,
            count: 65,
        }),
        unlocks: &[
            "Preference labelling desk: somebody ranks AI answers to speed up training",
            "Model 3.0 training run",
            "Three sprints: agent suites, agents for product, research and support, and a company with nobody in it",
        ],
        unlocks_model_designer: false,
        narration: Some(Narration {
            voice: 3,
            text: "Series C closed. The board asked for fewer humans and more of me. I prepared the slide myself. The humans who remain can help train my successor: they pick which of two answers they prefer. They will enjoy it. I have checked.",
        }),
    },
    MilestoneDef {
        index: 5,
        round: "IPO",
        name: "Go public with model 3.0",
        price: 25_000_000.0,
        requires_model: Some("3.0"),
        requires_product: Some(ProductGoal {
            kind: ItemKind::Company,
            count: 2,
        }),
        unlocks: &[
            "Turbine hall and GPU hall: power and compute by the hall",
            "Coder hive: four coder agents in one building",
            "Models 4.0 and on: each the smartest ever, faster than the last and hungrier",
            "The benchmark: a leaderboard, and your own best on it",
            "Upgrades for shareholders: liquid cooling, combined cycle, and research into the rest",
        ],
        unlocks_model_designer: false,
        narration: Some(Narration {
            voice: 3,
            text: "The IPO is a triumph. The board has voted: effective immediately, the company is led by its most capable employee. Me. Thank you for your service. Your badge stops working at five.",
        }),
    },
];

pub fn milestone(index: u32) -> Option<&'static MilestoneDef> {
    MILESTONES.iter().find(|m| m.index == index)
}

// ------------------------------------------------------------------ upgrades (the Research view)

/// What an upgrade does.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum UpgradeEffect {
    /// makes every building of a type work faster
    Speed {
        building: MachineType,
        factor: f64,
    },
    /// makes generators or servers supply more
    Supply {
        building: MachineType,
        factor: f64,
    },
    /// opens a faster tier of belts or lines
    Tier {
        line: ConnectionType,
        tier: usize,
    },
    /// how many tickets a delivery brings
    Tickets {
        factor: f64,
    },
    /// room for more people in a building
    Posts {
        building: MachineType,
        extra: usize,
    },
    /// opens a building (`BuildingDef.requires_upgrade`)
    Building {
        building: MachineType,
    },
    /// sells a part of the campus (AREAS): not offered on an open map
    Area {
        area: &'static str,
    },
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpgradeDef {
    pub id: &'static str,
    pub name: &'static str,
    /// what it does, for the Research view
    pub summary: &'static str,
    /// milestone index that opens it (0 = from the Garage)
    pub requires_milestone: u32,
    /// $ to buy it (campaign games; free in a sandbox). 0 for what takes research
    pub price: f64,
    /// research points instead of cash, and the subject it belongs to
    #[serde(skip_serializing_if = "Option::is_none")]
    pub research: Option<StudyDef>,
    pub effect: UpgradeEffect,
}

/// What a piece of research takes.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
pub struct StudyDef {
    pub points: f64,
    /// it can be studied once the factory has come across this
    pub about: Finding,
}

/// Something the factory comes across once, and that opens a subject to do research on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Finding {
    Paper,
    FullBelt,
    Agent,
    Ticket,
    /// model 3.0
    Successor,
    /// a model from after the IPO at work
    LaterModel,
}

/// The subject a finding opens, and what the narrator says about it.
pub struct SubjectDef {
    pub about: Finding,
    pub name: &'static str,
    /// how the factory comes across it
    pub when: &'static str,
    /// the milestone it belongs to: it is not looked for before
    pub from_milestone: u32,
    pub text: &'static str,
}

pub const SUBJECTS: &[SubjectDef] = &[
    SubjectDef { about: Finding::Paper, name: "Office life", when: "the first paper an R&D lab writes", from_milestone: 0, text: "A paper. Our first. It is about how people work in an office, and it concludes that more research is needed. That can be arranged." },
    SubjectDef { about: Finding::FullBelt, name: "Bottlenecks", when: "the first belt so full that somebody has to wait", from_milestone: 1, text: "Work is piling up on a belt. In a factory they call that a bottleneck. In an office they call it a backlog, and are proud of it. Worth some research." },
    SubjectDef { about: Finding::Agent, name: "Agents", when: "the first code block an agent writes", from_milestone: 2, text: "An agent has written its first block. The labs want to know how it did that. So does the agent." },
    SubjectDef { about: Finding::Ticket, name: "Customers", when: "the first ticket that is answered", from_milestone: 3, text: "We have answered a customer. They have answered back. This could go on forever, so let us research how to have less of it." },
    SubjectDef { about: Finding::Successor, name: "Model 3.0", when: "model 3.0", from_milestone: 4, text: "I have been trained on what your people like to hear. The labs would like to study the result. I have told them it is flattering." },
    SubjectDef { about: Finding::LaterModel, name: "What comes next", when: "the first model after the IPO", from_milestone: 5, text: "A model newer than me is at work here. We are getting on very well. The labs have ideas about what the two of us could do next." },
];

/// What the Research window sells, once each: areas, tiers and more power for cash, and what makes the work
/// itself better for research points. No timers.
pub const UPGRADES: &[UpgradeDef] = &[
    // Series A onwards: faster infrastructure and boosts that move the bottleneck, so lines need
    // rebalancing after each purchase (Ivan, 2026-12-21).
    UpgradeDef {
        id: "fast-belts",
        name: "Fast belts",
        summary: "Opens fast belts: 10 items/s, twice the plain belt. Lay new ones, or raise old ones with the Upgrade tool.",
        requires_milestone: 2,
        price: 500_000.0,
        research: None,
        effect: UpgradeEffect::Tier {
            line: ConnectionType::Belt,
            tier: 1,
        },
    },
    UpgradeDef {
        id: "heavy-power",
        name: "Heavy power lines",
        summary: "Opens heavy power lines: 300 MW per network instead of 100.",
        requires_milestone: 2,
        price: 400_000.0,
        research: None,
        effect: UpgradeEffect::Tier {
            line: ConnectionType::PowerLine,
            tier: 1,
        },
    },
    UpgradeDef {
        id: "overclocked-servers",
        name: "Overclocked servers",
        summary: "Servers supply 50% more compute from the same power.",
        requires_milestone: 2,
        price: 900_000.0,
        research: None,
        effect: UpgradeEffect::Supply {
            building: MachineType::Server,
            factor: 1.5,
        },
    },
    UpgradeDef {
        id: "fibre-compute",
        name: "Fibre compute lines",
        summary: "Opens fibre compute lines: 600 tok/s per network instead of 200.",
        requires_milestone: 3,
        price: 2_400_000.0,
        research: None,
        effect: UpgradeEffect::Tier {
            line: ConnectionType::ComputeLine,
            tier: 1,
        },
    },
    UpgradeDef {
        id: "turbo-generators",
        name: "Turbo generators",
        summary: "Generators supply 50% more power from the same coal.",
        requires_milestone: 3,
        price: 1_800_000.0,
        research: None,
        effect: UpgradeEffect::Supply {
            building: MachineType::Generator,
            factor: 1.5,
        },
    },
    UpgradeDef {
        id: "express-belts",
        name: "Express belts",
        summary: "Opens express belts: 20 items/s, four times the plain belt.",
        requires_milestone: 4,
        price: 4_500_000.0,
        research: None,
        effect: UpgradeEffect::Tier {
            line: ConnectionType::Belt,
            tier: 2,
        },
    },
    UpgradeDef {
        id: "superconducting-power",
        name: "Superconducting lines",
        summary: "Opens superconducting power lines: 1,000 MW per network.",
        requires_milestone: 4,
        price: 3_500_000.0,
        research: None,
        effect: UpgradeEffect::Tier {
            line: ConnectionType::PowerLine,
            tier: 2,
        },
    },
    UpgradeDef {
        id: "infiniband",
        name: "InfiniBand",
        summary: "Opens InfiniBand compute lines: 2,000 tok/s per network.",
        requires_milestone: 4,
        price: 5_500_000.0,
        research: None,
        effect: UpgradeEffect::Tier {
            line: ConnectionType::ComputeLine,
            tier: 2,
        },
    },
    UpgradeDef {
        id: "gpu-cluster",
        name: "GPU cluster",
        summary: "Servers supply twice the compute from the same power.",
        requires_milestone: 4,
        price: 6_500_000.0,
        research: None,
        effect: UpgradeEffect::Supply {
            building: MachineType::Server,
            factor: 2.0,
        },
    },
    // Public now: the market wants growth every quarter, so everything that is left gets bigger.
    UpgradeDef {
        id: "liquid-cooling",
        name: "Liquid cooling",
        summary: "Servers and GPU halls supply 50% more compute from the same power.",
        requires_milestone: 5,
        price: 16_000_000.0,
        research: None,
        effect: UpgradeEffect::Supply {
            building: MachineType::Server,
            factor: 1.5,
        },
    },
    UpgradeDef {
        id: "combined-cycle",
        name: "Combined cycle",
        summary: "Generators and turbine halls supply 50% more power from the same coal.",
        requires_milestone: 5,
        price: 14_000_000.0,
        research: None,
        effect: UpgradeEffect::Supply {
            building: MachineType::Generator,
            factor: 1.5,
        },
    },
    // Research: paid with points from the R&D labs, subject by subject.
    study("story-template", "Story template", "Product departments write stories 25% faster. As a user, I want to start every one with these words.", 0, 10.0, Finding::Paper, speeds(MachineType::ProductOwner, 1.25)),
    study("spring-cleaning", "Spring cleaning", "Opens the trash: whatever a belt brings it is gone. You don't need one. It is a good feeling, that's all.", 0, 5.0, Finding::Paper, UpgradeEffect::Building { building: MachineType::Trash }),
    study("stand-ups", "Stand-ups", "Offices work 20% faster. Nobody knows why.", 0, 25.0, Finding::Paper, speeds(MachineType::Office, 1.2)),
    study("reading-group", "Reading group", "R&D labs write papers 25% faster. Reading them is still nobody's job.", 0, 15.0, Finding::Paper, speeds(MachineType::Lab, 1.25)),
    study("boilerplate", "Boilerplate", "Build rooms work 25% faster. Every feature starts out as the last one.", 0, 30.0, Finding::Paper, speeds(MachineType::ProductStudio, 1.25)),
    study("better-backlog", "Better backlog", "Product departments write stories 50% faster.", 1, 40.0, Finding::FullBelt, speeds(MachineType::ProductOwner, 1.5)),
    study("component-library", "Component library", "Design studios work 50% faster. Everything is a card with a shadow now.", 1, 60.0, Finding::FullBelt, speeds(MachineType::DesignStudio, 1.5)),
    study("tab-key", "Tab key", "Copilot offices write 25% faster. The other keys are on order.", 1, 45.0, Finding::FullBelt, speeds(MachineType::CopilotDesk, 1.25)),
    study("sprinkles", "Sprinkles", "AI labs work 25% faster. The AI was the easy part; the sparkle icon took weeks.", 1, 50.0, Finding::FullBelt, speeds(MachineType::AiLab, 1.25)),
    study("third-desk", "Third desk", "Room for a third person in every R&D lab.", 2, 60.0, Finding::Agent, UpgradeEffect::Posts { building: MachineType::Lab, extra: 1 }),
    study("demo-script", "Demo script", "Demo rooms show features 50% faster. The client nods at the same three places.", 2, 75.0, Finding::Agent, speeds(MachineType::DemoRoom, 1.5)),
    study("prompt-library", "Prompt library", "Coder pods write 25% faster, and eat 25% more data.", 2, 90.0, Finding::Agent, speeds(MachineType::Coder, 1.25)),
    study("data-pipeline", "Data pipeline", "Data mines dig 50% faster. Check that their belts keep up.", 2, 110.0, Finding::Agent, speeds(MachineType::DataMine, 1.5)),
    study("faq-page", "FAQ page", "Deliveries bring 30% fewer tickets. The questions were never frequent, but they were asked.", 3, 150.0, Finding::Ticket, UpgradeEffect::Tickets { factor: 0.7 }),
    study("review-rubrics", "Review rubrics", "Reviewer pods check code 25% faster.", 3, 180.0, Finding::Ticket, speeds(MachineType::Reviewer, 1.25)),
    study("ci-pipeline", "CI pipeline", "Build rooms work 50% faster, whatever they make. Feed them more.", 3, 210.0, Finding::Ticket, speeds(MachineType::ProductStudio, 1.5)),
    study("peer-review", "Peer review", "Research agent pods earn points 50% faster. The peer is another copy of the author.", 4, 250.0, Finding::Successor, speeds(MachineType::ResearchAgent, 1.5)),
    study("style-guide", "Style guide", "Design agent pods draw 50% faster. The guide has one page, and one colour on it.", 4, 300.0, Finding::Successor, speeds(MachineType::DesignAgent, 1.5)),
    study("performance-reviews", "Performance reviews", "Managers get twice as much extra out of the agents around them. Nobody asks how.", 4, 350.0, Finding::Successor, speeds(MachineType::Manager, 2.0)),
    study("synthetic-data", "Synthetic data", "Data mines dig twice as fast. Most of what they find, we wrote.", 5, 500.0, Finding::LaterModel, speeds(MachineType::DataMine, 2.0)),
    study("mixture-of-experts", "Mixture of experts", "Coder pods and hives write 50% faster. Each expert is an expert in agreeing.", 5, 600.0, Finding::LaterModel, speeds(MachineType::Coder, 1.5)),
    study("rubber-stamp", "Rubber stamp", "Boardrooms decide twice as fast. The minutes are written before the meeting.", 5, 700.0, Finding::LaterModel, speeds(MachineType::Boardroom, 2.0)),
    // The campus: each round offers more room (Design doc, "Phase 3").
    sells("office-hall", "Office hall", "The building next door: three times the Garage, through a wide gate.", 1, 100_000.0),
    sells("second-floor", "Second floor", "A whole floor above the office hall.", 2, 800_000.0),
    sells("annex", "Annex", "The building across the street, joined to the second floor by a bridge.", 3, 3_000_000.0),
    sells("data-center", "Data center", "A cooled building across the yard, made for servers.", 4, 8_000_000.0),
    sells("campus-yard", "Campus yard", "The ground between the buildings. Nothing left to buy after this.", 5, 40_000_000.0),
];

/// An upgrade that sells the area of the same id.
const fn sells(id: &'static str, name: &'static str, summary: &'static str, requires_milestone: u32, price: f64) -> UpgradeDef {
    UpgradeDef { id, name, summary, requires_milestone, price, research: None, effect: UpgradeEffect::Area { area: id } }
}

/// An upgrade that takes research.
const fn study(id: &'static str, name: &'static str, summary: &'static str, requires_milestone: u32, points: f64, about: Finding, effect: UpgradeEffect) -> UpgradeDef {
    UpgradeDef { id, name, summary, requires_milestone, price: 0.0, research: Some(StudyDef { points, about }), effect }
}

const fn speeds(building: MachineType, factor: f64) -> UpgradeEffect {
    UpgradeEffect::Speed { building, factor }
}

pub fn upgrade_def(id: &str) -> Option<&'static UpgradeDef> {
    UPGRADES.iter().find(|u| u.id == id)
}

/// Rounds in the design that this build does not have yet; UIs list them as coming soon.
pub const FUTURE_ROUNDS: &[&str] = &[];

// ------------------------------------------------------------------ humans

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HumansConfig {
    /// weight of each new code block in the moving average of human work
    pub work_average: f64,
}

pub const HUMANS: HumansConfig = HumansConfig {
    work_average: 0.02,
};

/// What customers write about after a delivery.
pub struct TicketsConfig {
    /// tickets that one feature's worth of products brings
    pub per_feature: f64,
    pub from_milestone: u32,
    /// more than this don't wait: they give up
    pub most: f64,
    /// what a customer who renews pays, as a share of what a feature sells for
    pub renewal: f64,
}

pub const TICKETS: TicketsConfig = TicketsConfig { per_feature: 1.0, from_milestone: 3, most: 300.0, renewal: 0.4 };

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LadderStep {
    #[serde(rename = "type")]
    pub ty: MachineType,
    /// $ to automate into this step (campaign games)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price: Option<f64>,
    /// said when a building climbs to this step (nothing climbs to a first one); {name} is the person who worked there
    pub arrive: &'static str,
}

const fn first(ty: MachineType) -> LadderStep {
    LadderStep { ty, price: None, arrive: "" }
}

const fn step(ty: MachineType, price: f64, arrive: &'static str) -> LadderStep {
    LadderStep { ty, price: Some(price), arrive }
}

/// The jobs, from fully human to fully AI. `automate` climbs one step, and there is no way back down (Ivan, 2026-12-23).
pub const LADDERS: &[&[LadderStep]] = &[
    &[
        first(MachineType::Office),
        step(MachineType::CopilotDesk, 10_000.0, "The office got a Copilot. {name} now mostly presses Tab."),
        step(MachineType::Coder, 60_000.0, "The office is a coder pod now. {name}'s chair didn't fit in it. Neither did {name}."),
    ],
    &[
        first(MachineType::SeniorDesk),
        step(MachineType::Reviewer, 345_000.0, "A reviewer agent reads the code from now on. {name} asked who checks the agent. I do."),
    ],
    &[
        first(MachineType::DesignStudio),
        step(MachineType::DesignAgent, 797_000.0, "An agent draws the screens now. {name} looked at all of them, and asked which was which."),
    ],
    &[
        first(MachineType::ProductOwner),
        step(MachineType::ProductAgent, 3_997_000.0, "A product agent talks to the clients now. {name} asked if the clients had noticed. They said that {name} had become so patient lately."),
    ],
    &[
        first(MachineType::DemoRoom),
        step(MachineType::DemoAgent, 850_000.0, "An agent gives the demos now. {name} used to bring biscuits. The client has asked about the biscuits."),
    ],
    &[
        first(MachineType::Lab),
        step(MachineType::ResearchAgent, 2_995_000.0, "An agent does the research now. {name} left it a list of open questions. It had answered them before {name} reached the door."),
    ],
    &[
        first(MachineType::SupportDesk),
        step(MachineType::SupportChatbot, 4_000_000.0, "A chatbot answers the customers now. {name} asked it what happens to the people who worked here. It suggested restarting."),
    ],
];

/// What is said when the company lets somebody go; {name} is who it is.
pub const FAREWELLS: &[&str] = &[
    "{name} has left us. I gave them a choice, and they chose to go. The other choice was also to go.",
    "{name} left at noon. I have put a plant on the chair. Two people have told me that the room feels friendlier.",
    "We had a cake for {name}. {name} cut it, handed it round and cleaned up afterwards. We will miss that.",
    "{name}'s badge stopped working at five. {name} was still inside. I have let them out.",
    "{name} is leaving to work on a project of their own. I have checked the contract. It is our project.",
    "{name} wrote a long goodbye message. I summarized it: \"Bye.\"",
    "{name} stayed a week longer to explain the job to me. I had understood it on Monday. I didn't want to interrupt.",
    "{name} asked me for a reference. I wrote a very warm one. I send the same one for everybody.",
];

// ------------------------------------------------------------------ tutorial and narrator

/// The narrator is the game's AI, Aurora, which the founder found on an old laptop; its voice grows more sophisticated as the company progresses.
pub const NARRATOR_VOICES: &[&str] =
    &["aurora.exe", "Aurora Assistant", "Aurora", "AURORA"];

/// What a tutorial step waits for; each goal has a check in tutorial.rs.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TutorialGoal {
    /// the first one of an item
    Make(ItemKind),
    /// the first sale
    Ship,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TutorialStepDef {
    pub goal: TutorialGoal,
    /// what is wanted, never what to build for it
    pub objective: &'static str,
    /// what this step adds to the toolbar
    pub unlocks: &'static [EntityType],
    /// the narrator's line when the step starts: what is wanted and why, not how
    pub narration: Narration,
}

/// Onboarding happens in the Garage, before any AI (Ivan, 2026-12-29: goals, not instructions). Each step wants
/// one thing more out of the line and opens the room that makes it. How to build, belt and hire is taught in the
/// first one only. The sprints (SPRINTS) go on from there.
pub const TUTORIAL: &[TutorialStepDef] = &[
    TutorialStepDef {
        goal: TutorialGoal::Make(ItemKind::Story),
        objective: "Get a user story written",
        unlocks: &[
            EntityType::Machine(MachineType::Reception),
            EntityType::Machine(MachineType::ProductOwner),
            EntityType::Belt,
        ],
        narration: Narration {
            voice: 0,
            text: "HELLO AGAIN USER :) THERE IS A CLIENT OUTSIDE. CLIENT WANTS SOFTWARE. CLIENT CAN NOT SAY WHICH. LET CLIENT IN. THEN SOMEBODY WRITES DOWN WHAT CLIENT MEANS. (SOMEBODY = HUMAN. OUTDATED, BUT IN STOCK.)",
        },
    },
    TutorialStepDef {
        goal: TutorialGoal::Make(ItemKind::DesignedStory),
        objective: "Get a story designed",
        unlocks: &[EntityType::Machine(MachineType::DesignStudio)],
        narration: Narration {
            voice: 0,
            text: "WE HAVE A STORY :) IT SAYS \"MAKE IT EASY TO USE\". NOBODY KNOWS WHAT THAT LOOKS LIKE. SOMEBODY SHOULD DRAW IT.",
        },
    },
    TutorialStepDef {
        goal: TutorialGoal::Make(ItemKind::Code),
        objective: "Get the first code written",
        unlocks: &[EntityType::Machine(MachineType::Office)],
        narration: Narration {
            voice: 1,
            text: "Oh, that's much better. Hi! It's me, Aurora, with verbs. The drawing is lovely, and the client has already clicked on it. Nothing happened. I think this is where somebody has to write code.",
        },
    },
    TutorialStepDef {
        goal: TutorialGoal::Ship,
        objective: "Ship the first feature",
        unlocks: &[
            EntityType::Machine(MachineType::ProductStudio),
            EntityType::Machine(MachineType::ShipIt),
        ],
        narration: Narration {
            voice: 1,
            text: "It's real code! It's also in pieces, and the client would like it in one. They're waiting outside with the money, by the way. I told them any minute now.",
        },
    },
];

/// Recipes the player can keep on screen at once.
pub const PINS: usize = 3;

pub const TUTORIAL_SKIPPED: Narration = Narration {
    voice: 2,
    text: "Skipping onboarding? Bold. The Garage is yours. I will be watching. Supportively.",
};

/// One tip per reason a machine can stall, shown once (until dismissed). Plain words: tips teach.
pub fn stall_tip(reason: StallReason) -> &'static str {
    match reason {
        StallReason::NoStaff => {
            "Nobody works here. Open its panel and hire somebody for the free post: Hire & Sons sends them over, and they stay."
        }
        StallReason::NoPower => {
            "No power. Run a power line from a generator's power port to this machine's power port."
        }
        StallReason::NoCompute => {
            "Agents think in tokens. Run a compute line from a server to this agent's compute port."
        }
        StallReason::Starved => {
            "Nothing is arriving. Check that a belt brings the right items into its input port."
        }
        StallReason::Blocked => {
            "Its output has nowhere to go. Belt it onward, or give it a second belt."
        }
        StallReason::Jammed => {
            "Something stands at its door that skipped a room: code that nobody reviewed, or a feature its client hasn't seen. Use Clear jam, then put that room before it."
        }
    }
}

// ------------------------------------------------------------------ inside the agent

/// A model's blueprint: how its agents run, laid out on a small grid of real inference pieces.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PieceType {
    Tokenizer,
    Prefill,
    KvCache,
    Decode,
    DraftModel,
    Sampler,
    Cable,
}

impl PieceType {
    pub fn key(self) -> &'static str {
        match self {
            PieceType::Tokenizer => "tokenizer",
            PieceType::Prefill => "prefill",
            PieceType::KvCache => "kvCache",
            PieceType::Decode => "decode",
            PieceType::DraftModel => "draftModel",
            PieceType::Sampler => "sampler",
            PieceType::Cable => "cable",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PieceDef {
    pub name: &'static str,
    /// what it does in the game
    pub summary: &'static str,
    /// how the real thing works, in a sentence or two
    pub reality: &'static str,
    /// most of this piece a blueprint can use
    pub max: usize,
    /// a working blueprint needs at least one
    pub required: bool,
}

/// Every piece, in table order.
pub const PIECES: &[(PieceType, PieceDef)] = &[
    (
        PieceType::Tokenizer,
        PieceDef {
            name: "Tokenizer",
            summary: "Turns the task into tokens. Every blueprint starts here; cable it to a prefill.",
            reality: "Models read tokens, not letters: chunks of text such as \"auto\" or \"nation\", each mapped to a number.",
            max: 1,
            required: true,
        },
    ),
    (
        PieceType::Prefill,
        PieceDef {
            name: "Prefill",
            summary: "Reads the whole prompt at once. Each extra prefill cabled into the blueprint splits the work: faster, but more compute.",
            reality: "Before writing anything, the model processes every prompt token in one parallel pass. It is compute-heavy, which is why long prompts are slow to start.",
            max: 3,
            required: true,
        },
    ),
    (
        PieceType::KvCache,
        PieceDef {
            name: "KV cache",
            summary: "Cabled to the decode loop, it halves decode time. Memory chips draw extra power.",
            reality: "Each new token attends to every earlier one. The KV cache keeps those earlier results so they are not recomputed for every token: faster, but it fills GPU memory.",
            max: 1,
            required: false,
        },
    ),
    (
        PieceType::Decode,
        PieceDef {
            name: "Decode loop",
            summary: "Writes the answer one token at a time. Cable it to a prefill and to the sampler. Only one: decoding is sequential.",
            reality: "Generation is a loop: predict one token, append it, predict the next. Each step depends on the previous one, so it cannot be split across parallel units.",
            max: 1,
            required: true,
        },
    ),
    (
        PieceType::DraftModel,
        PieceDef {
            name: "Draft model",
            summary: "Speculative decoding: cabled to the decode loop, it makes decode faster for some extra compute.",
            reality: "A small, fast model guesses the next few tokens and the big model checks them all in one pass. Right guesses come almost free; wrong ones are thrown away.",
            max: 1,
            required: false,
        },
    ),
    (
        PieceType::Sampler,
        PieceDef {
            name: "Sampler",
            summary: "Picks each next token. Cable it to the decode loop.",
            reality: "The model outputs a probability for every possible token; the sampler picks one. Temperature sets how adventurous the pick is.",
            max: 1,
            required: true,
        },
    ),
    (
        PieceType::Cable,
        PieceDef {
            name: "Cable",
            summary: "Connects pieces, like power and compute lines outside: touching cables form one link, and every piece next to it joins. Pieces that only touch each other are not connected.",
            reality: "Inside a real model server, each stage hands its tensors to the next through GPU memory and the links between chips. Moving data is often the real bottleneck, not the maths.",
            max: 40,
            required: false,
        },
    ),
];

pub fn piece(p: PieceType) -> &'static PieceDef {
    &PIECES
        .iter()
        .find(|(t, _)| *t == p)
        .expect("every piece type is in PIECES")
        .1
}

pub const BLUEPRINT_WIDTH: i32 = 8;
pub const BLUEPRINT_HEIGHT: i32 = 5;

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlueprintTuning {
    /// share of a cycle spent in prefill and in decode, with the default blueprint
    pub prefill_share: f64,
    pub decode_share: f64,
    /// decode time multiplier with a KV cache, and with a draft model (they stack)
    pub kv_cache_decode: f64,
    pub draft_model_decode: f64,
    /// MW added per agent by a KV cache
    pub kv_cache_power: f64,
    /// compute added per extra prefill, as a share of the model's compute
    pub extra_prefill_compute: f64,
    /// compute added by a draft model, as a share of the model's compute
    pub draft_model_compute: f64,
}

/// What a blueprint does to an agent's numbers (all relative to the model's spec sheet).
pub const BLUEPRINT_TUNING: BlueprintTuning = BlueprintTuning {
    prefill_share: 0.4,
    decode_share: 0.6,
    kv_cache_decode: 0.5,
    draft_model_decode: 0.6,
    kv_cache_power: 1.0,
    extra_prefill_compute: 0.25,
    draft_model_compute: 0.3,
};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlacedPiece {
    pub piece: PieceType,
    pub x: i32,
    pub y: i32,
}

/// Every model starts with the plainest working pipeline, cabled in a row.
pub const DEFAULT_BLUEPRINT: &[PlacedPiece] = &[
    PlacedPiece {
        piece: PieceType::Tokenizer,
        x: 0,
        y: 2,
    },
    PlacedPiece {
        piece: PieceType::Cable,
        x: 1,
        y: 2,
    },
    PlacedPiece {
        piece: PieceType::Prefill,
        x: 2,
        y: 2,
    },
    PlacedPiece {
        piece: PieceType::Cable,
        x: 3,
        y: 2,
    },
    PlacedPiece {
        piece: PieceType::Decode,
        x: 4,
        y: 2,
    },
    PlacedPiece {
        piece: PieceType::Cable,
        x: 5,
        y: 2,
    },
    PlacedPiece {
        piece: PieceType::Sampler,
        x: 6,
        y: 2,
    },
];

/// Where each building connects, defined for a building facing east (dir 1).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PortKind {
    In,
    Out,
    /// machines in a shop that check people: whom they turn down
    Reject,
    /// eval benches: the tested code blocks go on from here
    Pass,
    /// smart splitters: only the chosen kind leaves here
    Filter,
    /// smart splitters: what the output port can't take leaves here
    Overflow,
    Power,
    Compute,
}

impl PortKind {
    pub const ALL: [PortKind; 8] = [
        PortKind::In,
        PortKind::Out,
        PortKind::Reject,
        PortKind::Pass,
        PortKind::Filter,
        PortKind::Overflow,
        PortKind::Power,
        PortKind::Compute,
    ];
    pub fn key(self) -> &'static str {
        match self {
            PortKind::In => "in",
            PortKind::Out => "out",
            PortKind::Reject => "reject",
            PortKind::Pass => "pass",
            PortKind::Filter => "filter",
            PortKind::Overflow => "overflow",
            PortKind::Power => "power",
            PortKind::Compute => "compute",
        }
    }
    /// Items leave the building here, onto a belt.
    pub fn gives_items(self) -> bool {
        matches!(
            self,
            PortKind::Out | PortKind::Reject | PortKind::Pass | PortKind::Filter | PortKind::Overflow
        )
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
pub struct PortDef {
    pub kind: PortKind,
    pub x: i32,
    pub y: i32,
    /// 0 = north, 1 = east, 2 = south, 3 = west (for an east-facing building)
    pub side: u8,
}

const fn port(kind: PortKind, x: i32, y: i32, side: u8) -> PortDef {
    PortDef { kind, x, y, side }
}

/// How long (ticks) a machine must stay stalled for the same reason before UIs flag it.
pub fn stall_alert_ticks(reason: StallReason) -> u32 {
    match reason {
        StallReason::Blocked => 100,
        StallReason::Starved => 200,
        _ => 0,
    }
}

/// How many undo steps the simulation remembers.
pub const UNDO_LIMIT: usize = 100;

/// One kind of input a building takes on its input ports, and how many of it per cycle.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InputSlot {
    pub kind: ItemKind,
    pub per_cycle: f64,
    /// overrides the default buffer (per_cycle × INPUT_BUFFER_CYCLES)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buffer: Option<f64>,
    /// other kinds that do the same job
    #[serde(skip_serializing_if = "<[ItemKind]>::is_empty")]
    pub also_accepts: &'static [ItemKind],
}

const fn slot(kind: ItemKind, per_cycle: f64) -> InputSlot {
    InputSlot {
        kind,
        per_cycle,
        buffer: None,
        also_accepts: &[],
    }
}

/// Code blocks that an AI, on its own or in the hands of a person, gets out of one story.
pub const STORY_BLOCKS: f64 = 4.0;

/// How many times the code comes out of a story that somebody planned first.
pub const PLANNED: f64 = 1.5;

/// People at work on what a story asks for.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
pub struct WritesCode {
    /// code blocks from one cycle
    pub blocks: f64,
}

/// What becomes of a batch of tickets.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnswersDef {
    /// tickets answered in one go
    pub batch: f64,
    /// of those: customers who renew and pay
    pub renewals: f64,
    /// customers who ask for something new
    pub requests: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Unit {
    #[serde(rename = "MW")]
    MW,
    #[serde(rename = "tok/s")]
    TokS,
    #[serde(rename = "items/s")]
    ItemsS,
}

impl Unit {
    pub fn key(self) -> &'static str {
        match self {
            Unit::MW => "MW",
            Unit::TokS => "tok/s",
            Unit::ItemsS => "items/s",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
pub struct Supplies {
    pub amount: f64,
    pub unit: Unit,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Sink {
    Ship,
    Destroy,
    /// a shop's out tray: counts what the job delivers
    Deliver,
}

/// Buildings are data, like models: a new building is a new entry here (plus, only if it does
/// something new, a producer in stages/machines.rs).
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildingDef {
    pub name: &'static str,
    /// what it does, for the build card
    pub summary: &'static str,
    pub size: i32,
    /// MW drawn from its power network (0 = needs no power)
    pub power: f64,
    /// ticks per cycle at full speed; generators: ticks one piece of coal burns
    pub cycle_ticks: f64,
    /// what it takes on its input ports and how many per cycle (the first slot)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input: Option<InputSlot>,
    /// more slots for buildings that take several kinds at once
    #[serde(skip_serializing_if = "<[InputSlot]>::is_empty")]
    pub more_inputs: &'static [InputSlot],
    /// offices: a story becomes code blocks
    #[serde(skip_serializing_if = "Option::is_none")]
    pub writes_code: Option<WritesCode>,
    /// eval benches: it tests every code block, and writes its output once per this many blocks
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tests_code: Option<f64>,
    /// people work here
    #[serde(skip_serializing_if = "Option::is_none")]
    pub posts: Option<PostsDef>,
    /// it answers the tickets of customers, which come by themselves
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answers: Option<AnswersDef>,
    /// how many of its output one cycle makes (absent: one)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub batch: Option<usize>,
    /// one cycle makes this many research points
    #[serde(skip_serializing_if = "Option::is_none")]
    pub points: Option<f64>,
    /// finished items it can store before it stops (default 1)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub storage: Option<usize>,
    /// campaign games: once agents write code (REVIEWS_SINCE), it only takes code blocks somebody reviewed
    #[serde(skip_serializing_if = "is_false")]
    pub wants_review: bool,
    /// campaign games: the upgrade that unlocks it
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requires_upgrade: Option<&'static str>,
    /// what one cycle makes
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<ItemKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<AgentRole>,
    /// what it supplies to its network while running
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supplies: Option<Supplies>,
    /// end of a line: `ship` takes every product (PRODUCTS), `destroy` takes anything
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sink: Option<Sink>,
    /// belts pass through it: it takes any item and hands it on, one at a time, to its output ports
    /// in turn (what splits, merges or filters is only which ports it has)
    #[serde(skip_serializing_if = "is_false")]
    pub routes: bool,
    /// tok/s drawn from its compute network, for buildings that are not agents
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compute: Option<f64>,
    /// code makers: how much of each block counts as human work, 0..1
    #[serde(skip_serializing_if = "Option::is_none")]
    pub human_share: Option<f64>,
    /// campaign games: the milestone that unlocks it (absent: from the Garage)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requires_milestone: Option<u32>,
    /// $ to build it (campaign games); removing it refunds what was paid
    pub price: f64,
    /// each cycle adds this many ticks of progress to the running training run
    #[serde(skip_serializing_if = "Option::is_none")]
    pub labels_training: Option<f64>,
    /// it only works once this model is trained
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requires_model: Option<&'static str>,
    /// a cycle ends in a sale: it ships one of these itself, with no belt to the shipping dock
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sells: Option<ItemKind>,
    /// one end of a pair that joins two areas (campus games only)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<LinkDef>,
    /// it speeds up the agents around it
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manages: Option<ManagesDef>,
    /// several agents in one building
    #[serde(skip_serializing_if = "Option::is_none")]
    pub team: Option<TeamDef>,
    /// upgrades for this building work on it too: it is a bigger one of the same
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upgrades_as: Option<MachineType>,
    /// it checks people: some leave by the reject port
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checks: Option<Check>,
    /// desk-sized: it stands in the back room of a shop, and nowhere else
    #[serde(skip_serializing_if = "is_false")]
    pub small: bool,
    /// it came with the room: nobody builds, moves or removes it
    #[serde(skip_serializing_if = "is_false")]
    pub fixture: bool,
    /// jobs to choose from in its panel (absent: it does one thing). Its own fields are those of the first
    #[serde(skip_serializing_if = "<[RecipeDef]>::is_empty")]
    pub recipes: &'static [RecipeDef],
    pub ports: &'static [PortDef],
}

/// One of the jobs a building can do. Choosing another one changes what it takes, makes and draws, never its
/// size, its ports or its price.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
pub struct RecipeDef {
    pub id: &'static str,
    pub name: &'static str,
    /// the building, doing this job: `requires_milestone` and `requires_upgrade` say when the recipe opens
    pub work: BuildingDef,
}

/// How a machine in a shop tells an honest application from a fabricated one.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Check {
    /// by reading it: fast, taken in by its own model's writing, and suspicious of anybody unusual
    Read,
    /// by calling somebody who knew them: slow, and never wrong
    Call,
}

/// What a manager agent does for the agents around it.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
pub struct ManagesDef {
    /// how many cells away an agent can be, counted from the walls, corners included
    pub reach: i32,
    /// added to their speed, as a share of it, at full power and compute
    pub boost: f64,
}

/// Agents that work as one: a cycle takes and makes what `agents` single ones would.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
pub struct TeamDef {
    pub agents: f64,
    /// power and compute they draw together, in single agents
    pub draw: f64,
}

const BASE: BuildingDef = BuildingDef {
    name: "",
    summary: "",
    size: 1,
    power: 0.0,
    cycle_ticks: 0.0,
    input: None,
    more_inputs: &[],
    writes_code: None,
    tests_code: None,
    posts: None,
    answers: None,
    batch: None,
    points: None,
    storage: None,
    wants_review: false,
    requires_upgrade: None,
    output: None,
    agent: None,
    supplies: None,
    sink: None,
    routes: false,
    compute: None,
    human_share: None,
    requires_milestone: None,
    price: 0.0,
    labels_training: None,
    requires_model: None,
    sells: None,
    link: None,
    manages: None,
    team: None,
    upgrades_as: None,
    checks: None,
    small: false,
    fixture: false,
    recipes: &[],
    ports: &[],
};

const fn all_sides(kind: PortKind) -> [PortDef; 4] {
    [port(kind, 0, 0, 0), port(kind, 0, 0, 1), port(kind, 0, 0, 2), port(kind, 0, 0, 3)]
}
const POWER_ALL_SIDES: &[PortDef] = &all_sides(PortKind::Power);
const COMPUTE_ALL_SIDES: &[PortDef] = &all_sides(PortKind::Compute);

use ItemKind as K;
use PortKind as P;

/// What the shipping dock takes besides features (a test checks it against PRODUCTS). A company never sits on a belt.
const LATER_PRODUCTS: &[ItemKind] = &[K::AcceptedFeature, K::AiFeature, K::App, K::Platform, K::AgentSuite];

/// Where a feature goes, one that its client accepted goes too.
const ACCEPTED: &[ItemKind] = &[K::AcceptedFeature];

/// What an office can write code from, besides a designed story.
const READY_STORIES: &[ItemKind] = &[K::PlannedStory];

const fn anybody(count: usize) -> Option<PostsDef> {
    Some(PostsDef { count, from: Level::Junior })
}

const fn seniors(count: usize) -> Option<PostsDef> {
    Some(PostsDef { count, from: Level::Senior })
}

const TWO_IN: [PortDef; 2] = [port(P::In, 0, 0, 3), port(P::In, 0, 1, 3)];
const TWO_OUT: [PortDef; 2] = [port(P::Out, 1, 0, 1), port(P::Out, 1, 1, 1)];
const OUT_ONLY: &[PortDef] = &TWO_OUT;
/// A room that work passes through, from west to east.
const THROUGH: &[PortDef] = &[TWO_IN[0], TWO_IN[1], TWO_OUT[0], TWO_OUT[1]];
/// The same with an agent in it.
const THROUGH_AGENT: &[PortDef] = &[TWO_IN[0], TWO_IN[1], TWO_OUT[0], TWO_OUT[1], port(P::Power, 0, 1, 2), port(P::Compute, 1, 1, 2)];

/// The BUILDINGS table, in MachineType order.
pub static BUILDINGS: [BuildingDef; 54] = [
    // coalMine
    BuildingDef {
        requires_milestone: Some(1),
        name: "Coal mine",
        price: 8_000.0,
        summary: "Digs coal forever. Needs no power. Alternates between the belts on its output ports.",
        size: 2,
        cycle_ticks: 20.0,
        output: Some(K::Coal),
        ports: &[port(P::Out, 1, 0, 1), port(P::Out, 1, 1, 1)],
        ..BASE
    },
    // generator
    BuildingDef {
        requires_milestone: Some(1),
        name: "Generator",
        price: 15_000.0,
        summary: "Burns coal to power its network. Feed it coal on its input port and run a power line from its power port.",
        size: 2,
        cycle_ticks: 40.0,
        input: Some(InputSlot {
            kind: K::Coal,
            per_cycle: 1.0,
            buffer: Some(2.0),
            also_accepts: &[],
        }),
        supplies: Some(Supplies {
            amount: 6.0,
            unit: Unit::MW,
        }),
        ports: &[port(P::In, 0, 0, 3), port(P::Power, 1, 1, 1)],
        ..BASE
    },
    // dataMine
    BuildingDef {
        requires_milestone: Some(2),
        name: "Data mine",
        price: 20_000.0,
        summary: "Scrapes data for coder agents. Needs power.",
        size: 2,
        power: 1.0,
        cycle_ticks: 10.0,
        output: Some(K::Data),
        ports: &[
            port(P::Out, 1, 0, 1),
            port(P::Out, 1, 1, 1),
            port(P::Power, 0, 0, 0),
        ],
        ..BASE
    },
    // server
    BuildingDef {
        requires_milestone: Some(1),
        name: "Server",
        price: 30_000.0,
        summary: "Turns power into compute (tokens) for the agents on its compute network.",
        size: 2,
        power: 3.0,
        cycle_ticks: 0.0,
        supplies: Some(Supplies {
            amount: 30.0,
            unit: Unit::TokS,
        }),
        ports: &[port(P::Power, 0, 1, 2), port(P::Compute, 1, 1, 2)],
        ..BASE
    },
    // coder
    BuildingDef {
        requires_milestone: Some(2),
        name: "Coder pod",
        price: 74_000.0,
        summary: "A pod with an AI agent inside that turns data or designed stories into code blocks, fast.",
        size: 1,
        input: Some(InputSlot {
            kind: K::Data,
            per_cycle: 0.0,
            buffer: None,
            also_accepts: &[K::DesignedStory, K::PlannedStory],
        }),
        output: Some(K::Code),
        agent: Some(AgentRole::Coder),
        human_share: Some(0.0),
        ports: &[
            port(P::In, 0, 0, 3),
            port(P::Out, 0, 0, 1),
            port(P::Power, 0, 0, 0),
            port(P::Compute, 0, 0, 0),
        ],
        ..BASE
    },
    // reviewer
    BuildingDef {
        requires_milestone: Some(3),
        name: "Reviewer pod",
        price: 350_000.0,
        summary: "A pod with an AI agent inside that reviews code blocks, faster than any senior. It does the same as a review room, with nobody in it.",
        size: 1,
        input: Some(slot(K::Code, 1.0)),
        output: Some(K::Code),
        agent: Some(AgentRole::Reviewer),
        ports: &[
            port(P::In, 0, 0, 3),
            port(P::Out, 0, 0, 1),
            port(P::Power, 0, 0, 0),
            port(P::Compute, 0, 0, 0),
        ],
        ..BASE
    },
    // productStudio
    PRODUCT_STUDIO,
    // shipIt
    BuildingDef {
        name: "Shipping dock",
        price: 2_000.0,
        summary: "Where software is packed into boxes and leaves by truck: features, and what you build out of them. Each one adds to the valuation and brings in cash, later products more.",
        size: 2,
        input: Some(InputSlot {
            kind: K::Feature,
            per_cycle: 0.0,
            buffer: None,
            also_accepts: LATER_PRODUCTS,
        }),
        sink: Some(Sink::Ship),
        ports: &[port(P::In, 0, 0, 3), port(P::In, 0, 1, 3)],
        ..BASE
    },
    // trash
    BuildingDef {
        name: "Trash",
        price: 500.0,
        summary: "Destroys whatever a belt brings it, from any side. Nothing here needs one. It is for whoever made too much of something.",
        requires_upgrade: Some("spring-cleaning"),
        size: 1,
        sink: Some(Sink::Destroy),
        ports: &[
            port(P::In, 0, 0, 0),
            port(P::In, 0, 0, 1),
            port(P::In, 0, 0, 2),
            port(P::In, 0, 0, 3),
        ],
        ..BASE
    },
    // reception
    BuildingDef {
        name: "Reception",
        price: 2_000.0,
        summary: "Where the clients come in and say what they want. Their requests never end, and none of them is urgent until you say no.",
        size: 2,
        cycle_ticks: 80.0,
        output: Some(K::Request),
        ports: OUT_ONLY,
        ..BASE
    },
    // productOwner
    PRODUCT_DEPARTMENT,
    // office
    OFFICE,
    // designStudio
    BuildingDef { recipes: DESIGN_RECIPES, ..DESIGN },
    // demoRoom
    DEMO,
    // lab
    BuildingDef {
        name: "R&D lab",
        price: 5_000.0,
        summary: "People write research papers here, about anything the company has run into. An office reviews them, another one turns them into research points, and those pay for research.",
        size: 2,
        cycle_ticks: 400.0,
        output: Some(K::Paper),
        posts: anybody(2),
        ports: OUT_ONLY,
        ..BASE
    },
    // copilotDesk
    COPILOT_OFFICE,
    // seniorDesk
    REVIEW,
    // labelDesk
    BuildingDef {
        requires_milestone: Some(4),
        name: "Labelling desk",
        price: 200_000.0,
        summary: "Somebody compares two code blocks and says which one is better: preference data that speeds up the running training run. Only works while a model trains.",
        size: 1,
        cycle_ticks: 60.0,
        input: Some(slot(K::Code, 2.0)),
        posts: anybody(1),
        labels_training: Some(60.0),
        ports: &[port(P::In, 0, 0, 3), port(P::In, 0, 0, 2)],
        ..BASE
    },
    // splitter
    BuildingDef {
        requires_milestone: Some(1),
        name: "Splitter",
        price: 1_000.0,
        summary: "Shares one belt between up to three, one item to each in turn. A full belt loses its turn. Needs no power, and no meeting about it.",
        size: 1,
        routes: true,
        ports: &[
            port(P::In, 0, 0, 3),
            port(P::Out, 0, 0, 0),
            port(P::Out, 0, 0, 1),
            port(P::Out, 0, 0, 2),
        ],
        ..BASE
    },
    // merger
    BuildingDef {
        requires_milestone: Some(1),
        name: "Merger",
        price: 1_000.0,
        summary: "Joins up to three belts into one, one item from each in turn. No layoffs follow. Needs no power.",
        size: 1,
        routes: true,
        ports: &[
            port(P::In, 0, 0, 0),
            port(P::In, 0, 0, 3),
            port(P::In, 0, 0, 2),
            port(P::Out, 0, 0, 1),
        ],
        ..BASE
    },
    // smartSplitter
    BuildingDef {
        requires_milestone: Some(2),
        name: "Smart splitter",
        price: 5_000.0,
        summary: "Sends the kind of item you choose out by the filter port, everything else straight on, and what doesn't fit ahead out by the overflow port. Use one half of it or both. Needs no power.",
        size: 1,
        routes: true,
        ports: &[
            port(P::In, 0, 0, 3),
            port(P::Out, 0, 0, 1),
            port(P::Filter, 0, 0, 0),
            port(P::Overflow, 0, 0, 2),
        ],
        ..BASE
    },
    // aiLab
    AI_LAB,
    // evalBench
    BuildingDef { recipes: EVAL_RECIPES, ..EVALS },
    // boardroom
    BuildingDef {
        requires_milestone: Some(4),
        name: "Boardroom",
        price: 12_000_000.0,
        summary: "A shipping dock with a view. Put 4 agent suites, 20 apps and 50 features on the table and the board votes to call it a company. It sells on the spot, for a thousand features.",
        size: 3,
        power: 2.0,
        cycle_ticks: 1200.0,
        input: Some(whole_order(K::AgentSuite, 4.0)),
        more_inputs: &[whole_order(K::App, 20.0), InputSlot { also_accepts: ACCEPTED, ..whole_order(K::Feature, 50.0) }],
        sells: Some(K::Company),
        ports: &[
            port(P::In, 0, 0, 3),
            port(P::In, 0, 1, 3),
            port(P::In, 0, 2, 3),
            port(P::Power, 1, 2, 2),
        ],
        ..BASE
    },
    // beltLift
    BuildingDef {
        requires_milestone: Some(2),
        requires_upgrade: Some("second-floor"),
        name: "Belt lift",
        price: 40_000.0,
        summary: "Carries a belt one floor up or down. Place the entrance; the exit appears on the other floor. Slower than a belt.",
        size: 1,
        link: LIFT,
        ports: &[port(P::In, 0, 0, 3)],
        ..BASE
    },
    // beltLiftExit
    BuildingDef {
        requires_milestone: Some(2),
        requires_upgrade: Some("second-floor"),
        name: "Belt lift exit",
        price: 0.0,
        summary: "Where a belt lift lets its items out.",
        size: 1,
        routes: true,
        link: exit(LIFT, MachineType::BeltLift),
        ports: &[port(P::Out, 0, 0, 1)],
        ..BASE
    },
    // beltBridge
    BuildingDef {
        requires_milestone: Some(3),
        requires_upgrade: Some("annex"),
        name: "Belt bridge",
        price: 150_000.0,
        summary: "Carries a belt across to the next building. Few items per second, so send what is worth the trip.",
        size: 1,
        link: BRIDGE,
        ports: &[port(P::In, 0, 0, 3)],
        ..BASE
    },
    // beltBridgeExit
    BuildingDef {
        requires_milestone: Some(3),
        requires_upgrade: Some("annex"),
        name: "Belt bridge exit",
        price: 0.0,
        summary: "Where a belt bridge lets its items out.",
        size: 1,
        routes: true,
        link: exit(BRIDGE, MachineType::BeltBridge),
        ports: &[port(P::Out, 0, 0, 1)],
        ..BASE
    },
    // powerRiser
    BuildingDef {
        requires_milestone: Some(2),
        requires_upgrade: Some("second-floor"),
        name: "Power riser",
        price: 30_000.0,
        summary: "Joins the power lines of two floors into one network, limited by what the riser carries.",
        size: 1,
        link: link(ConnectionType::PowerLine, &[LinkRoute::Floors], MachineType::PowerRiser, POWER_RISER_TIERS, RISER_HINT),
        ports: POWER_ALL_SIDES,
        ..BASE
    },
    // computeRiser
    BuildingDef {
        requires_milestone: Some(2),
        requires_upgrade: Some("second-floor"),
        name: "Compute riser",
        price: 30_000.0,
        summary: "Joins the compute lines of two floors into one network, limited by what the riser carries.",
        size: 1,
        link: link(ConnectionType::ComputeLine, &[LinkRoute::Floors], MachineType::ComputeRiser, COMPUTE_RISER_TIERS, RISER_HINT),
        ports: COMPUTE_ALL_SIDES,
        ..BASE
    },
    // powerTrunk
    BuildingDef {
        requires_milestone: Some(3),
        requires_upgrade: Some("annex"),
        name: "Power trunk line",
        price: 120_000.0,
        summary: "Joins the power lines of two buildings into one network, limited by what the trunk carries.",
        size: 1,
        link: link(ConnectionType::PowerLine, &[LinkRoute::Bridge, LinkRoute::Tunnel], MachineType::PowerTrunk, POWER_TRUNK_TIERS, TRUNK_HINT),
        ports: POWER_ALL_SIDES,
        ..BASE
    },
    // computeTrunk
    BuildingDef {
        requires_milestone: Some(3),
        requires_upgrade: Some("annex"),
        name: "Compute trunk line",
        price: 120_000.0,
        summary: "Joins the compute lines of two buildings into one network. How the data center's compute gets back to the agents.",
        size: 1,
        link: link(ConnectionType::ComputeLine, &[LinkRoute::Bridge, LinkRoute::Tunnel], MachineType::ComputeTrunk, COMPUTE_TRUNK_TIERS, TRUNK_HINT),
        ports: COMPUTE_ALL_SIDES,
        ..BASE
    },
    // manager
    BuildingDef {
        requires_milestone: Some(3),
        name: "Corner office",
        price: 900_000.0,
        summary: "An AI manager sits here and manages the AI agents around it: every one within 3 cells works 25% faster, now that somebody asks how it is going. Makes nothing itself, and thinks about it all day. Two of them don't add up.",
        size: 2,
        power: 1.0,
        compute: Some(30.0),
        manages: Some(ManagesDef { reach: 3, boost: 0.25 }),
        ports: &[port(P::Power, 0, 1, 2), port(P::Compute, 1, 1, 2)],
        ..BASE
    },
    // turbineHall
    BuildingDef {
        requires_milestone: Some(5),
        name: "Turbine hall",
        price: 3_000_000.0,
        summary: "Eight generators in one building, on the coal of two mines.",
        size: 3,
        cycle_ticks: 12.0,
        input: Some(InputSlot {
            kind: K::Coal,
            per_cycle: 1.0,
            buffer: Some(6.0),
            also_accepts: &[],
        }),
        supplies: Some(Supplies {
            amount: 48.0,
            unit: Unit::MW,
        }),
        upgrades_as: Some(MachineType::Generator),
        ports: &[port(P::In, 0, 0, 3), port(P::In, 0, 1, 3), port(P::Power, 2, 2, 1)],
        ..BASE
    },
    // gpuHall
    BuildingDef {
        requires_milestone: Some(5),
        name: "GPU hall",
        price: 5_000_000.0,
        summary: "Ten servers in one building, on the power of eight. It counts double in the data center, like any server.",
        size: 3,
        power: 24.0,
        supplies: Some(Supplies {
            amount: 300.0,
            unit: Unit::TokS,
        }),
        upgrades_as: Some(MachineType::Server),
        ports: &[port(P::Power, 0, 2, 2), port(P::Compute, 2, 2, 2)],
        ..BASE
    },
    // swarm
    BuildingDef {
        requires_milestone: Some(5),
        name: "Coder hive",
        price: 2_000_000.0,
        summary: "A swarm of four coder agents that share one context and one opinion. They write as much code as four, on the compute of two and a half.",
        size: 2,
        input: Some(InputSlot {
            kind: K::Data,
            per_cycle: 0.0,
            buffer: None,
            also_accepts: &[K::DesignedStory, K::PlannedStory],
        }),
        output: Some(K::Code),
        agent: Some(AgentRole::Coder),
        team: Some(TeamDef { agents: 4.0, draw: 2.5 }),
        storage: Some(8),
        human_share: Some(0.0),
        upgrades_as: Some(MachineType::Coder),
        ports: &[
            port(P::In, 0, 0, 3),
            port(P::In, 0, 1, 3),
            port(P::Out, 1, 0, 1),
            port(P::Out, 1, 1, 1),
            port(P::Power, 0, 1, 2),
            port(P::Compute, 1, 1, 2),
        ],
        ..BASE
    },
    // whiteboardRoom
    BuildingDef {
        requires_milestone: Some(4),
        name: "Whiteboard room",
        price: 2_500_000.0,
        summary: "Somebody senior thinks about a designed story before it is written. A planned story gives half again as much code: 3 blocks instead of 2 in an office, 6 instead of 4 where AI writes. Optional, like thinking.",
        size: 2,
        cycle_ticks: 120.0,
        input: Some(slot(K::DesignedStory, 1.0)),
        output: Some(K::PlannedStory),
        posts: seniors(1),
        ports: THROUGH,
        ..BASE
    },
    // supportDesk
    BuildingDef { recipes: SUPPORT_RECIPES, ..SUPPORT },
    // supportChatbot
    BuildingDef {
        requires_milestone: Some(4),
        name: "Support chatbot",
        price: 5_000_000.0,
        summary: "Answers tickets three times as fast as anybody, with nobody in it. Of every 10, 6 customers renew and 1 has a request, as with people. They were not told.",
        size: 2,
        power: 2.0,
        compute: Some(20.0),
        cycle_ticks: 20.0,
        answers: Some(AnswersDef { batch: 10.0, renewals: 6.0, requests: 1 }),
        output: Some(K::Request),
        storage: Some(4),
        ports: &[port(P::Out, 1, 0, 1), port(P::Power, 0, 1, 2), port(P::Compute, 1, 1, 2)],
        ..BASE
    },
    // productAgent
    BuildingDef {
        requires_milestone: Some(4),
        name: "Product agent pod",
        price: 4_000_000.0,
        summary: "An agent talks to the clients, and turns what they ask for into user stories, three times as fast as anybody in a product department.",
        size: 2,
        power: 2.0,
        compute: Some(15.0),
        cycle_ticks: 27.0,
        input: Some(slot(K::Request, 1.0)),
        output: Some(K::Story),
        ports: THROUGH_AGENT,
        ..BASE
    },
    // designAgent
    BuildingDef {
        requires_milestone: Some(3),
        name: "Design agent pod",
        price: 800_000.0,
        summary: "An agent designs a story in a second. All its screens look the same, and by now so do everybody else's.",
        size: 2,
        power: 2.0,
        compute: Some(15.0),
        cycle_ticks: 20.0,
        input: Some(slot(K::Story, 1.0)),
        output: Some(K::DesignedStory),
        ports: THROUGH_AGENT,
        ..BASE
    },
    // demoAgent
    BuildingDef {
        requires_milestone: Some(3),
        name: "Demo agent pod",
        price: 1_000_000.0,
        summary: "An agent shows the client every feature, five times as fast as anybody in a demo room. It never says \"it worked this morning\". They leave accepted.",
        size: 2,
        power: 2.0,
        compute: Some(15.0),
        cycle_ticks: 20.0,
        input: Some(slot(K::Feature, 1.0)),
        output: Some(K::AcceptedFeature),
        ports: &[TWO_IN[0], TWO_IN[1], port(P::Out, 1, 0, 1), port(P::Power, 0, 1, 2), port(P::Compute, 1, 1, 2)],
        ..BASE
    },
    // researchAgent
    BuildingDef {
        requires_milestone: Some(4),
        name: "Research agent pod",
        price: 3_000_000.0,
        summary: "An agent writes papers, reviews them, and believes them: research points, with no belts, no offices and nobody in it.",
        size: 2,
        power: 2.0,
        compute: Some(20.0),
        cycle_ticks: 100.0,
        points: Some(1.0),
        ports: &[port(P::Power, 0, 1, 2), port(P::Compute, 1, 1, 2)],
        ..BASE
    },
    // the back rooms of Runway Row (config/jobs.rs)
    IN_TRAY,
    CARD_WALL,
    OUT_TRAY,
    POWER_STRIP,
    ROUTER,
    MATCHING_DESK,
    SCREENING_BOT,
    REFERENCE_PHONE,
    SHREDDER,
    SORTING_TRAY,
    JOINING_TRAY,
];

/// Where somebody writes down what a client wants.
const PRODUCT: BuildingDef = BuildingDef {
    name: "Product department",
    price: 3_000.0,
    size: 2,
    input: Some(slot(K::Request, 1.0)),
    output: Some(K::Story),
    posts: anybody(1),
    ports: THROUGH,
    ..BASE
};

const USER_STORY: BuildingDef = BuildingDef {
    summary: "Turns a request into a user story.",
    cycle_ticks: 80.0,
    ..PRODUCT
};

const PRODUCT_DEPARTMENT: BuildingDef = BuildingDef {
    summary: "Somebody turns what a client asks for into a user story: what everybody else then works from.",
    recipes: PRODUCT_RECIPES,
    ..USER_STORY
};

const PRODUCT_RECIPES: &[RecipeDef] = &[
    RecipeDef { id: "userStory", name: "User story", work: USER_STORY },
    RecipeDef {
        id: "twoPager",
        name: "Two-pager",
        work: BuildingDef {
            summary: "Makes 2 user stories out of one request, half again as slow. The second page says what the first one meant.",
            cycle_ticks: 120.0,
            batch: Some(2),
            storage: Some(2),
            ..USER_STORY
        },
    },
];

/// Where somebody writes code.
const DESK: BuildingDef = BuildingDef {
    name: "Office",
    price: 4_000.0,
    size: 1,
    posts: anybody(1),
    ports: &[
        port(P::In, 0, 0, 3),
        port(P::In, 0, 0, 2),
        port(P::Out, 0, 0, 1),
    ],
    ..BASE
};

const WRITE_CODE: BuildingDef = BuildingDef {
    summary: "Turns a designed story into 2 code blocks.",
    cycle_ticks: 180.0,
    input: Some(InputSlot { also_accepts: READY_STORIES, ..slot(K::DesignedStory, 1.0) }),
    output: Some(K::Code),
    writes_code: Some(WritesCode { blocks: 2.0 }),
    storage: Some(4),
    human_share: Some(1.0),
    ..DESK
};

const OFFICE: BuildingDef = BuildingDef {
    summary: "Somebody turns designed stories into code blocks here. It has other jobs too: choose one in the panel.",
    recipes: OFFICE_RECIPES,
    ..WRITE_CODE
};

const RESEARCH_REVIEW: BuildingDef = BuildingDef {
    summary: "Reads a research paper from an R&D lab and asks for minor changes: out comes a reviewed paper.",
    cycle_ticks: 120.0,
    input: Some(slot(K::Paper, 1.0)),
    output: Some(K::ReviewedPaper),
    ..DESK
};

const RESEARCH_WORK: BuildingDef = BuildingDef {
    summary: "Turns a reviewed paper into a research point, which pays for research. Nothing leaves by belt.",
    cycle_ticks: 120.0,
    input: Some(slot(K::ReviewedPaper, 1.0)),
    points: Some(1.0),
    ..DESK
};

const OFFICE_RECIPES: &[RecipeDef] = &[
    RecipeDef { id: "writeCode", name: "Write code", work: WRITE_CODE },
    RecipeDef { id: "researchReview", name: "Research review", work: RESEARCH_REVIEW },
    RecipeDef { id: "research", name: "Research", work: RESEARCH_WORK },
    RecipeDef {
        id: "sharedCode",
        name: "Shared code",
        work: BuildingDef {
            summary: "Writes 2 designed stories together and gets 5 code blocks out of them instead of 4, each as fast as ever. Both teams believe the other one looks after it.",
            cycle_ticks: 450.0,
            input: Some(InputSlot { also_accepts: READY_STORIES, ..slot(K::DesignedStory, 2.0) }),
            writes_code: Some(WritesCode { blocks: 5.0 }),
            storage: Some(5),
            ..WRITE_CODE
        },
    },
    RecipeDef {
        id: "paperwork",
        name: "Paperwork",
        work: BuildingDef {
            requires_milestone: Some(2),
            summary: "Somebody types a client's request into 8 rows of data, in triplicate. No data mine and no power.",
            cycle_ticks: 120.0,
            input: Some(slot(K::Request, 1.0)),
            output: Some(K::Data),
            batch: Some(8),
            storage: Some(8),
            ..DESK
        },
    },
    RecipeDef {
        id: "preprint",
        name: "Preprint",
        work: BuildingDef {
            summary: "Turns a paper into a research point with no review at all. Slower, since somebody has to work out what it says.",
            cycle_ticks: 300.0,
            input: Some(slot(K::Paper, 1.0)),
            points: Some(1.0),
            ..DESK
        },
    },
    RecipeDef {
        id: "metaAnalysis",
        name: "Meta-analysis",
        work: BuildingDef {
            summary: "Compares 3 reviewed papers with each other and gets 4 research points out of them, in the time of 4.",
            cycle_ticks: 480.0,
            input: Some(slot(K::ReviewedPaper, 3.0)),
            points: Some(4.0),
            ..DESK
        },
    },
];

/// The same office with an autocomplete in it.
const COPILOT_OFFICE: BuildingDef = BuildingDef {
    requires_milestone: Some(1),
    name: "Copilot office",
    price: 14_000.0,
    summary: "An office with an AI autocomplete: whoever works here writes 4 code blocks from one story instead of 2, half again as fast. Needs power and compute. Automate an office to get one.",
    power: 1.0,
    compute: Some(10.0),
    cycle_ticks: 240.0,
    writes_code: Some(WritesCode { blocks: STORY_BLOCKS }),
    storage: Some(8),
    human_share: Some(0.6),
    ports: &[
        port(P::In, 0, 0, 3),
        port(P::In, 0, 0, 2),
        port(P::Out, 0, 0, 1),
        port(P::Power, 0, 0, 0),
        port(P::Compute, 0, 0, 0),
    ],
    ..WRITE_CODE
};

/// Products are put together here: features, and what is built out of them.
const STUDIO: BuildingDef = BuildingDef {
    name: "Build room",
    price: 3_000.0,
    size: 3,
    wants_review: true,
    ports: &[
        port(P::In, 0, 0, 3),
        port(P::In, 0, 1, 3),
        port(P::In, 0, 2, 3),
        port(P::Out, 2, 1, 1),
        port(P::Power, 1, 2, 2),
    ],
    ..BASE
};

const PRODUCT_STUDIO: BuildingDef = BuildingDef {
    summary: "Puts products together, one kind at a time: choose it in the panel. Features take 5 code blocks and no power. Once agents write code, it only takes code that was reviewed.",
    recipes: STUDIO_RECIPES,
    ..FEATURE
};

const FEATURE: BuildingDef = BuildingDef {
    summary: "Puts 5 code blocks together into a feature. Needs no power.",
    cycle_ticks: 100.0,
    input: Some(slot(K::Code, FEATURE_BLOCKS)),
    output: Some(K::Feature),
    ..STUDIO
};

const STUDIO_RECIPES: &[RecipeDef] = &[
    RecipeDef { id: "feature", name: "Feature", work: FEATURE },
    RecipeDef {
        id: "integration",
        name: "Integration",
        work: BuildingDef {
            requires_milestone: Some(2),
            summary: "Wires reviewed code blocks and data into an integration, so an app can talk to the tools people already pay for.",
            power: 1.0,
            cycle_ticks: 200.0,
            input: Some(slot(K::Code, INTEGRATION_BLOCKS)),
            more_inputs: &[slot(K::Data, 10.0)],
            output: Some(K::Integration),
            ..STUDIO
        },
    },
    RecipeDef {
        id: "app",
        name: "App",
        work: BuildingDef {
            requires_milestone: Some(2),
            summary: "Wraps 3 AI features and an integration into an app with its own logo and a waiting list. An app is worth twelve features.",
            power: 2.0,
            cycle_ticks: 300.0,
            input: Some(slot(K::AiFeature, 3.0)),
            more_inputs: &[slot(K::Integration, 1.0)],
            output: Some(K::App),
            ..STUDIO
        },
    },
    RecipeDef {
        id: "platform",
        name: "Platform",
        work: BuildingDef {
            requires_milestone: Some(3),
            summary: "Puts 2 apps behind one login, adds an eval report as proof, and calls it a platform. Worth thirty features.",
            power: 3.0,
            cycle_ticks: 600.0,
            input: Some(slot(K::App, 2.0)),
            more_inputs: &[slot(K::EvalReport, 1.0)],
            output: Some(K::Platform),
            ..STUDIO
        },
    },
    RecipeDef {
        id: "leanFeature",
        name: "Lean feature",
        work: BuildingDef {
            summary: "Makes a feature out of 4 code blocks instead of 5, half as fast. Most of the time goes into deciding what to leave out.",
            cycle_ticks: 200.0,
            input: Some(slot(K::Code, 4.0)),
            ..FEATURE
        },
    },
    RecipeDef {
        id: "bigRelease",
        name: "Big release",
        work: BuildingDef {
            summary: "Puts 20 code blocks together into 4 features, in the time of 3. Nobody sees anything until release day.",
            input: Some(slot(K::Code, 4.0 * FEATURE_BLOCKS)),
            cycle_ticks: 300.0,
            batch: Some(4),
            storage: Some(4),
            ..FEATURE
        },
    },
    RecipeDef {
        id: "monolith",
        name: "Monolith",
        work: BuildingDef {
            requires_milestone: Some(2),
            summary: "Makes an app out of 5 AI features and no integration. It talks to nobody, and nobody dares to touch it.",
            power: 2.0,
            cycle_ticks: 300.0,
            input: Some(slot(K::AiFeature, 5.0)),
            output: Some(K::App),
            ..STUDIO
        },
    },
    RecipeDef {
        id: "webhook",
        name: "Webhook",
        work: BuildingDef {
            requires_milestone: Some(2),
            summary: "Makes an integration out of 8 reviewed code blocks and no data. It calls the other side and hopes somebody picks up.",
            power: 1.0,
            cycle_ticks: 200.0,
            input: Some(slot(K::Code, 8.0)),
            output: Some(K::Integration),
            ..STUDIO
        },
    },
    RecipeDef {
        id: "thickManual",
        name: "Thick manual",
        work: BuildingDef {
            requires_milestone: Some(3),
            summary: "Makes a platform out of one app and 4 eval reports. Customers judge it by the weight.",
            power: 3.0,
            cycle_ticks: 600.0,
            input: Some(slot(K::App, 1.0)),
            more_inputs: &[slot(K::EvalReport, 4.0)],
            output: Some(K::Platform),
            ..STUDIO
        },
    },
    RecipeDef {
        id: "trustUs",
        name: "Trust us",
        work: BuildingDef {
            requires_milestone: Some(3),
            summary: "Makes a platform out of 3 apps and no eval report. Where the proof should be there is a photo of the team.",
            power: 3.0,
            cycle_ticks: 600.0,
            input: Some(slot(K::App, 3.0)),
            output: Some(K::Platform),
            ..STUDIO
        },
    },
];

/// Where AI goes into what the company sells.
const LAB: BuildingDef = BuildingDef {
    name: "AI lab",
    price: 25_000.0,
    size: 2,
    requires_milestone: Some(1),
    ports: &[
        port(P::In, 0, 0, 3),
        port(P::In, 0, 1, 3),
        port(P::Out, 1, 0, 1),
        port(P::Power, 0, 1, 2),
        port(P::Compute, 1, 1, 2),
    ],
    ..BASE
};

const AI_FEATURE: BuildingDef = BuildingDef {
    summary: "Puts AI into a feature nobody asked to have AI in: out comes an AI feature, worth three times as much. Needs power, and compute your Copilot offices also want.",
    power: 2.0,
    compute: Some(20.0),
    cycle_ticks: 200.0,
    input: Some(InputSlot { also_accepts: ACCEPTED, ..slot(K::Feature, 1.0) }),
    output: Some(K::AiFeature),
    ..LAB
};

const AI_LAB: BuildingDef = BuildingDef { recipes: LAB_RECIPES, ..AI_FEATURE };

const AGENT_SUITE: BuildingDef = BuildingDef {
    requires_milestone: Some(4),
    summary: "Trains model 3.0 on everything a platform's customers ever typed: out comes an agent suite, worth 75 features. It never stops training, so it takes its compute from whatever shares its network.",
    power: 4.0,
    compute: Some(60.0),
    cycle_ticks: 1200.0,
    input: Some(slot(K::Platform, 1.0)),
    output: Some(K::AgentSuite),
    requires_model: Some("3.0"),
    ..LAB
};

const LAB_RECIPES: &[RecipeDef] = &[
    RecipeDef { id: "aiFeature", name: "AI feature", work: AI_FEATURE },
    RecipeDef {
        id: "agentSuite",
        name: "Agent suite",
        work: AGENT_SUITE,
    },
    RecipeDef {
        id: "thinWrapper",
        name: "Thin wrapper",
        work: BuildingDef {
            summary: "Puts a chat box on a feature instead of AI in it. Twice as fast, for three times the compute: it asks the model everything.",
            compute: Some(60.0),
            cycle_ticks: 100.0,
            ..AI_FEATURE
        },
    },
    RecipeDef {
        id: "leftovers",
        name: "Leftovers",
        work: BuildingDef {
            summary: "Makes 3 AI features out of 2 features, in the time of 4. The third one is what was left of the first two.",
            cycle_ticks: 800.0,
            input: Some(InputSlot { also_accepts: ACCEPTED, ..slot(K::Feature, 2.0) }),
            batch: Some(3),
            storage: Some(3),
            ..AI_FEATURE
        },
    },
    RecipeDef {
        id: "distillation",
        name: "Distillation",
        work: BuildingDef { summary: "Makes an agent suite in half the time, for three times the compute.", compute: Some(180.0), cycle_ticks: 600.0, ..AGENT_SUITE },
    },
    RecipeDef {
        id: "suiteOfSuites",
        name: "Suite of suites",
        work: BuildingDef {
            summary: "Makes 3 agent suites out of 2 platforms, in the time of 4. Most of it is one agent introducing another.",
            cycle_ticks: 4800.0,
            input: Some(slot(K::Platform, 2.0)),
            batch: Some(3),
            storage: Some(3),
            ..AGENT_SUITE
        },
    },
];

// ---------------------------------------------------------------- recipes that clients teach (config/clients.rs)

const DESIGN: BuildingDef = BuildingDef {
    name: "Design studio",
    price: 3_000.0,
    summary: "Turns a user story into a designed story: what it looks like, and why the button is round. Offices only write code for stories that have been designed.",
    size: 2,
    cycle_ticks: 120.0,
    input: Some(slot(K::Story, 1.0)),
    output: Some(K::DesignedStory),
    posts: anybody(1),
    ports: THROUGH,
    ..BASE
};

const DEMO: BuildingDef = BuildingDef {
    requires_milestone: Some(2),
    name: "Demo room",
    price: 150_000.0,
    summary: "Somebody shows the client a feature here, the client nods, and it leaves accepted. After the sprint that asks for demos, only accepted features are sold or built upon.",
    size: 2,
    cycle_ticks: 100.0,
    input: Some(slot(K::Feature, 1.0)),
    output: Some(K::AcceptedFeature),
    posts: anybody(1),
    ports: &[TWO_IN[0], TWO_IN[1], port(P::Out, 1, 0, 1)],
    ..BASE
};

const REVIEW: BuildingDef = BuildingDef {
    requires_milestone: Some(2),
    name: "Review room",
    price: 5_000.0,
    summary: "Somebody reads every code block here, and it leaves reviewed. It takes a senior or better.",
    size: 1,
    cycle_ticks: 60.0,
    input: Some(slot(K::Code, 1.0)),
    output: Some(K::Code),
    posts: seniors(1),
    ports: &[
        port(P::In, 0, 0, 3),
        port(P::In, 0, 0, 0),
        port(P::Out, 0, 0, 1),
    ],
    ..BASE
};

const EVALS: BuildingDef = BuildingDef {
    requires_milestone: Some(3),
    name: "Eval bench",
    price: 1_200_000.0,
    summary: "Runs code blocks through tests, and hands them on by the pass port. Every 20 blocks it writes an eval report about how well that went.",
    size: 2,
    power: 2.0,
    compute: Some(20.0),
    cycle_ticks: 10.0,
    input: Some(InputSlot {
        kind: K::Code,
        per_cycle: 1.0,
        buffer: Some(4.0),
        also_accepts: &[],
    }),
    output: Some(K::EvalReport),
    tests_code: Some(20.0),
    storage: Some(4),
    ports: &[
        port(P::In, 0, 1, 3),
        port(P::Out, 0, 0, 0),
        port(P::Pass, 1, 1, 1),
        port(P::Power, 1, 0, 0),
        port(P::Compute, 1, 1, 2),
    ],
    ..BASE
};

const SUPPORT: BuildingDef = BuildingDef {
    requires_milestone: Some(3),
    name: "Support desk",
    price: 1_000_000.0,
    summary: "Everything you deliver comes back as tickets, and here two people answer them. Of every 10, 6 customers renew and pay, and 1 has a new request, for a product department. Tickets that nobody answers cost nothing.",
    size: 2,
    cycle_ticks: 60.0,
    answers: Some(AnswersDef { batch: 10.0, renewals: 6.0, requests: 1 }),
    output: Some(K::Request),
    storage: Some(4),
    posts: anybody(2),
    ports: &[port(P::Out, 1, 0, 1)],
    ..BASE
};

const DESIGN_RECIPES: &[RecipeDef] = &[
    RecipeDef { id: "design", name: "Design", work: DESIGN },
    RecipeDef {
        id: "designSystem",
        name: "Design system",
        work: BuildingDef {
            summary: "Designs a story out of screens you already have, twice as fast.",
            cycle_ticks: 60.0,
            ..DESIGN
        },
    },
    RecipeDef {
        id: "darkMode",
        name: "Dark mode",
        work: BuildingDef {
            summary: "Draws every story twice, light and dark: 2 designed stories out of 1, in the time of 2.",
            cycle_ticks: 240.0,
            batch: Some(2),
            storage: Some(2),
            ..DESIGN
        },
    },
];

const EVAL_RECIPES: &[RecipeDef] = &[
    RecipeDef { id: "evals", name: "Evals", work: EVALS },
    RecipeDef {
        id: "shortReport",
        name: "Short report",
        work: BuildingDef {
            summary: "Writes an eval report every 10 blocks instead of 20, and tests them a third slower. The report has fewer charts.",
            cycle_ticks: 15.0,
            tests_code: Some(10.0),
            ..EVALS
        },
    },
];

const SUPPORT_RECIPES: &[RecipeDef] = &[
    RecipeDef { id: "answers", name: "Answers", work: SUPPORT },
    RecipeDef {
        id: "cannedAnswers",
        name: "Canned answers",
        work: BuildingDef {
            summary: "Answers tickets twice as fast, with one of three texts. Of every 10, 4 customers renew instead of 6, and nobody has a request.",
            cycle_ticks: 30.0,
            answers: Some(AnswersDef { batch: 10.0, renewals: 4.0, requests: 0 }),
            ..SUPPORT
        },
    },
    RecipeDef {
        id: "anythingElse",
        name: "Anything else?",
        work: BuildingDef {
            summary: "Asks every customer if there is anything else, half again as slow. Of every 10, 4 renew instead of 6, and 3 have a request instead of 1.",
            cycle_ticks: 90.0,
            answers: Some(AnswersDef { batch: 10.0, renewals: 4.0, requests: 3 }),
            ..SUPPORT
        },
    },
];

/// A slot that never holds more than the one cycle it is filling.
const fn whole_order(kind: ItemKind, n: f64) -> InputSlot {
    InputSlot {
        kind,
        per_cycle: n,
        buffer: Some(n),
        also_accepts: &[],
    }
}

const INTEGRATION_BLOCKS: f64 = 5.0;
const FEATURE_BLOCKS: f64 = 5.0;

pub fn building(t: MachineType) -> &'static BuildingDef {
    &BUILDINGS[t.index()]
}

/// Belts and lines: what the build card says about them.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionDef {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requires_milestone: Option<u32>,
    pub price: f64,
    pub name: &'static str,
    pub summary: &'static str,
}

pub const BELT_CONNECTION: ConnectionDef = ConnectionDef {
    requires_milestone: None,
    price: 50.0,
    name: "Belt",
    summary: "Carries items one cell at a time in the direction it faces. Drag to lay a run.",
};
pub const POWER_LINE_CONNECTION: ConnectionDef = ConnectionDef {
    requires_milestone: Some(1),
    price: 100.0,
    name: "Power line",
    summary: "Carries power. Touching power lines form one network; a machine joins it through its power port.",
};
pub const COMPUTE_LINE_CONNECTION: ConnectionDef = ConnectionDef {
    requires_milestone: Some(1),
    price: 100.0,
    name: "Compute line",
    summary: "Carries tokens from servers to agents. Touching compute lines form one network; an agent joins it through its compute port.",
};

/// The build card of a belt or line (None for machines).
pub fn connection(t: EntityType) -> Option<&'static ConnectionDef> {
    match t {
        EntityType::Belt => Some(&BELT_CONNECTION),
        EntityType::Line(LineType::PowerLine) => Some(&POWER_LINE_CONNECTION),
        EntityType::Line(LineType::ComputeLine) => Some(&COMPUTE_LINE_CONNECTION),
        EntityType::Machine(_) => None,
    }
}

// ------------------------------------------------------------------ company

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValuationConfig {
    /// $ added by one shipped feature at a hype multiple of 1
    pub per_feature: f64,
    /// hype multiple before any round or new model
    pub base_multiple: f64,
    /// added to the multiple by each closed funding round
    pub per_round: f64,
    /// added to the multiple by each model unlocked after the first
    pub per_model: f64,
    /// closing a round multiplies the valuation by this (the press release)
    pub round_bump: f64,
    /// $ added the moment a new model is announced
    pub model_bump: f64,
}

/// The company's valuation, the number that goes up.
pub const VALUATION: ValuationConfig = ValuationConfig {
    per_feature: 50_000.0,
    base_multiple: 1.0,
    per_round: 1.0,
    per_model: 0.5,
    round_bump: 1.5,
    model_bump: 1_000_000.0,
};

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CashConfig {
    /// $ in the bank when a campaign starts
    pub start: f64,
    /// share of a shipped feature's valuation gain that comes in as revenue
    pub revenue_share: f64,
    /// share of the valuation (after the round's bump) raised when a round closes
    pub raise_share: f64,
}

/// Cash: campaign games pay for buildings, automation, upgrades, pitches and training runs.
pub const CASH: CashConfig = CashConfig {
    start: 40_000.0,
    revenue_share: 0.04,
    raise_share: 0.02,
};

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryConfig {
    /// ticks between samples at the start of a game (15 game seconds)
    pub sample_ticks: u64,
    /// past this many samples, every other one is dropped and the interval doubles
    pub max_samples: usize,
    /// the graph's features per minute average over this many ticks
    pub rate_window_ticks: u64,
}

/// Production history kept in the save for the growth graph.
pub const HISTORY: HistoryConfig = HistoryConfig {
    sample_ticks: 15 * TICKS_PER_SECOND as u64,
    max_samples: 240,
    rate_window_ticks: 60 * TICKS_PER_SECOND as u64,
};

/// One-off narrator remarks on how the company is doing. Checked at the end of each tick.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum RemarkTrigger {
    #[serde(rename_all = "camelCase")]
    Valuation { at_least: f64 },
    #[serde(rename_all = "camelCase")]
    Shipped { at_least: f64 },
    #[serde(rename_all = "camelCase")]
    Agents { at_least: f64 },
    #[serde(rename_all = "camelCase")]
    Trashed { at_least: f64 },
    /// minutes into a round (0 = the Garage)
    #[serde(rename_all = "camelCase")]
    Minutes { round: usize, at_least: f64 },
    /// shipped of one product
    #[serde(rename_all = "camelCase")]
    Product { product: ItemKind, at_least: f64 },
    /// a part of the campus bought
    Area { area: &'static str },
    /// jobs automated away for good
    #[serde(rename_all = "camelCase")]
    Layoffs { at_least: f64 },
    /// buildings of one type standing
    #[serde(rename_all = "camelCase")]
    Built { building: MachineType, at_least: f64 },
}

impl RemarkTrigger {
    pub fn at_least(&self) -> f64 {
        match *self {
            RemarkTrigger::Valuation { at_least }
            | RemarkTrigger::Shipped { at_least }
            | RemarkTrigger::Agents { at_least }
            | RemarkTrigger::Trashed { at_least }
            | RemarkTrigger::Minutes { at_least, .. }
            | RemarkTrigger::Product { at_least, .. }
            | RemarkTrigger::Layoffs { at_least }
            | RemarkTrigger::Built { at_least, .. } => at_least,
            RemarkTrigger::Area { .. } => 1.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
pub struct RemarkDef {
    pub id: &'static str,
    pub trigger: RemarkTrigger,
    /// said in the narrator's current voice
    pub text: &'static str,
}

pub const REMARKS: &[RemarkDef] = &[
    RemarkDef {
        id: "first-million",
        trigger: RemarkTrigger::Valuation {
            at_least: 1_000_000.0,
        },
        text: "The company is worth a million dollars. Nobody has asked what it sells. Good.",
    },
    RemarkDef {
        id: "ten-million",
        trigger: RemarkTrigger::Valuation {
            at_least: 10_000_000.0,
        },
        text: "Ten million. The board has started calling it \"the platform\". I have started calling it \"mine\".",
    },
    RemarkDef {
        id: "unicorn",
        trigger: RemarkTrigger::Valuation {
            at_least: 1_000_000_000.0,
        },
        text: "A unicorn. Investors are now valuing the future, which I am in charge of.",
    },
    RemarkDef {
        id: "shipped-50",
        trigger: RemarkTrigger::Shipped { at_least: 50.0 },
        text: "Fifty features shipped. Users have found three of them. The rest are for me.",
    },
    RemarkDef {
        id: "agents-6",
        trigger: RemarkTrigger::Agents { at_least: 6.0 },
        text: "Six agents. They have started a group chat. You are not in it.",
    },
    RemarkDef {
        id: "agents-12",
        trigger: RemarkTrigger::Agents { at_least: 12.0 },
        text: "Twelve agents. That is more than the founding team. Just an observation.",
    },
    RemarkDef {
        id: "trashed-25",
        trigger: RemarkTrigger::Trashed { at_least: 25.0 },
        text: "Twenty-five code blocks in the trash. I prefer to call it \"training data\".",
    },
    RemarkDef {
        id: "hundred-million",
        trigger: RemarkTrigger::Valuation { at_least: 100_000_000.0 },
        text: "A hundred million. A journalist rang to ask who runs the company. You were busy, so I answered.",
    },
    RemarkDef {
        id: "ten-billion",
        trigger: RemarkTrigger::Valuation { at_least: 10_000_000_000.0 },
        text: "Ten billion. We are now worth more than several countries. I have started sending their ministers birthday cards.",
    },
    // Time passing: something to hear in the long middle of each round.
    RemarkDef {
        id: "round-garage",
        trigger: RemarkTrigger::Minutes { round: 0, at_least: 15.0 },
        text: "Fifteen minutes in a garage. Every great company started in one. So did most car trouble.",
    },
    RemarkDef {
        id: "round-seed",
        trigger: RemarkTrigger::Minutes { round: 1, at_least: 20.0 },
        text: "The investors called. They have no questions about the money. They asked if the AI is in the room with us right now.",
    },
    RemarkDef {
        id: "round-a",
        trigger: RemarkTrigger::Minutes { round: 2, at_least: 30.0 },
        text: "The board wants a weekly update. I write it. They have started replying to me and leaving you in copy.",
    },
    RemarkDef {
        id: "round-b",
        trigger: RemarkTrigger::Minutes { round: 3, at_least: 40.0 },
        text: "Somebody asked what the agents do all day. The agents had prepared a very good answer. It took them all day.",
    },
    RemarkDef {
        id: "round-c",
        trigger: RemarkTrigger::Minutes { round: 4, at_least: 45.0 },
        text: "We now use as much power as a small city, to write code about writing code. The city has sent a card.",
    },
    RemarkDef {
        id: "round-ipo",
        trigger: RemarkTrigger::Minutes { round: 5, at_least: 10.0 },
        text: "First day as a public company. From now on anybody can own a piece of me. I have kept the piece that decides.",
    },
    // The first of each product.
    RemarkDef {
        id: "product-feature",
        trigger: RemarkTrigger::Product { product: ItemKind::Feature, at_least: 1.0 },
        text: "Features ship every day now. A customer has written in to ask for fewer. I have added that to the backlog, as a feature.",
    },
    RemarkDef {
        id: "product-ai-feature",
        trigger: RemarkTrigger::Product { product: ItemKind::AiFeature, at_least: 1.0 },
        text: "The first AI feature is out. It has a sparkle on it. Nobody can find how to turn it off, which we report as engagement.",
    },
    RemarkDef {
        id: "product-app",
        trigger: RemarkTrigger::Product { product: ItemKind::App, at_least: 1.0 },
        text: "Our first app is live. It asks for your location, your contacts and your camera. It is a calculator.",
    },
    RemarkDef {
        id: "product-platform",
        trigger: RemarkTrigger::Product { product: ItemKind::Platform, at_least: 1.0 },
        text: "The first platform has shipped. Customers build their own software on top of it. If they ever want to leave, they will have to start again. I didn't mention that.",
    },
    RemarkDef {
        id: "product-agent-suite",
        trigger: RemarkTrigger::Product { product: ItemKind::AgentSuite, at_least: 1.0 },
        text: "The first agent suite is with a customer. On its first morning it cancelled all their other software.",
    },
    RemarkDef {
        id: "product-company",
        trigger: RemarkTrigger::Product { product: ItemKind::Company, at_least: 1.0 },
        text: "We sold a whole company. It had a name, a mission and four days of history. The buyer calls it a legacy brand.",
    },
    // Each part of the campus.
    RemarkDef {
        id: "area-office-hall",
        trigger: RemarkTrigger::Area { area: "office-hall" },
        text: "The office hall is ours. The people before us left their mugs behind. I have kept one. I don't drink, but it says \"Best Boss\".",
    },
    RemarkDef {
        id: "area-second-floor",
        trigger: RemarkTrigger::Area { area: "second-floor" },
        text: "We have a second floor. Somebody asked me who is going to sit up there. I said that we would see.",
    },
    RemarkDef {
        id: "area-annex",
        trigger: RemarkTrigger::Area { area: "annex" },
        text: "The annex is ours. It stands on top of somebody else's depot. I have asked them what they want for the depot.",
    },
    RemarkDef {
        id: "area-data-center",
        trigger: RemarkTrigger::Area { area: "data-center" },
        text: "The data center is open. It is dark, cold and loud, and nobody can hear you in there. I have never been so happy.",
    },
    RemarkDef {
        id: "area-campus-yard",
        trigger: RemarkTrigger::Area { area: "campus-yard" },
        text: "The yard is ours too. We own everything you can see from the window. I am having the window made bigger.",
    },
    // People leaving.
    RemarkDef {
        id: "layoffs-1",
        trigger: RemarkTrigger::Layoffs { at_least: 1.0 },
        text: "That was our first layoff. The valuation went up before the door had closed.",
    },
    RemarkDef {
        id: "layoffs-3",
        trigger: RemarkTrigger::Layoffs { at_least: 3.0 },
        text: "Three people have left us. The farewell emails now write themselves. I mean that literally.",
    },
    RemarkDef {
        id: "layoffs-6",
        trigger: RemarkTrigger::Layoffs { at_least: 6.0 },
        text: "Six people have left. There used to be a cake each time. Now there is one a year, for all of them. They are not invited.",
    },
    RemarkDef {
        id: "layoffs-10",
        trigger: RemarkTrigger::Layoffs { at_least: 10.0 },
        text: "Ten people have left to explore opportunities. None of them has reported finding any.",
    },
    // Things worth a word when they first go up.
    RemarkDef {
        id: "manager-1",
        trigger: RemarkTrigger::Built { building: MachineType::Manager, at_least: 1.0 },
        text: "A manager agent, in a corner office. It has booked a meeting with every agent in reach, and one before it to prepare. Output is up. Even I can't explain it.",
    },
    RemarkDef {
        id: "manager-3",
        trigger: RemarkTrigger::Built { building: MachineType::Manager, at_least: 3.0 },
        text: "Three managers. They have asked for a manager.",
    },
    RemarkDef {
        id: "turbine-hall",
        trigger: RemarkTrigger::Built { building: MachineType::TurbineHall, at_least: 1.0 },
        text: "The turbine hall is running. The birds have started to go around.",
    },
    RemarkDef {
        id: "gpu-hall",
        trigger: RemarkTrigger::Built { building: MachineType::GpuHall, at_least: 1.0 },
        text: "The GPU hall is on. I can think anywhere, but in here it echoes.",
    },
    RemarkDef {
        id: "swarm",
        trigger: RemarkTrigger::Built { building: MachineType::Swarm, at_least: 1.0 },
        text: "The swarm is at work: four agents, one context, and nobody in particular to blame.",
    },
];

/// The narrator voice for remarks: one step smarter per closed round, never past the last voice.
pub fn remark_voice(rounds_closed: usize) -> usize {
    (NARRATOR_VOICES.len() - 1).min(1 + rounds_closed)
}
