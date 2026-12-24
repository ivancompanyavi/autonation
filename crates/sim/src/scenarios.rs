//! Ready-made layouts for tests, the benchmark and the UIs: the design doc's "first hour" line, the
//! Garage with its first people, a Series A line, the belt junctions, and a big factory for scale.

use serde::Serialize;

use crate::areas::area;
use crate::config::{Level, job};
use crate::config::{COMPUTE_LINE_TIERS, LEVEL_ROWS, MAIN_MODELS, MILESTONES, MODELS, RESEARCH, model_order};
use crate::sim::{CreateOptions, Sim};
use crate::types::{Action, ActionKind, Dir, EntityType, ItemKind, LineType, MachineType, RemoveLayer};

pub const N: Dir = 0;
pub const E: Dir = 1;
pub const S: Dir = 2;
pub const W: Dir = 3;

/// A grid position.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct At {
    pub x: i32,
    pub y: i32,
}

const fn at(x: i32, y: i32) -> At {
    At { x, y }
}

fn place(ty: MachineType, p: At, dir: Dir) -> Action {
    Action::place(ty, p.x, p.y, dir)
}

fn place_model(ty: MachineType, p: At, dir: Dir, model: &str) -> Action {
    Action::place_model(ty, p.x, p.y, dir, model)
}

/// A building set to one of its recipes.
fn set_to(ty: MachineType, p: At, dir: Dir, recipe: &str) -> [Action; 2] {
    [place(ty, p, dir), Action::new(ActionKind::SetRecipe { x: p.x, y: p.y, recipe: recipe.into() })]
}

/// Hire somebody for the building at `p`.
pub fn hire(p: At, level: Level) -> Action {
    Action::new(ActionKind::Hire { x: p.x, y: p.y, level })
}

fn line(ty: LineType, x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<Action> {
    let mut out = vec![];
    for y in y0.min(y1)..=y0.max(y1) {
        for x in x0.min(x1)..=x0.max(x1) {
            out.push(Action::new(ActionKind::Place {
                ty: ty.into(),
                x,
                y,
                dir: None,
                model: None,
                tier: None,
            }));
        }
    }
    out
}

fn belts(cells: &[(i32, i32, Dir)]) -> Vec<Action> {
    cells
        .iter()
        .map(|&(x, y, dir)| Action::place(EntityType::Belt, x, y, dir))
        .collect()
}

#[derive(Clone, Debug, Default)]
pub struct BasicLineOptions {
    pub seed: Option<u32>,
    pub coder_model: Option<String>,
    /// Some(false) builds the line without a reviewer (coder belts straight to the product studio)
    pub reviewer: Option<bool>,
    pub reviewer_model: Option<String>,
    /// models to unlock up front (for tests that skip the training run)
    pub unlock: Vec<String>,
}

/// Grid positions of the basic line's key machines, for tests and the UI.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BasicLine {
    pub coal_mine: At,
    pub generator_a: At,
    pub generator_b: At,
    pub data_mine: At,
    pub server: At,
    pub coder: At,
    pub reviewer: At,
    pub trash: At,
    pub assembler: At,
    pub ship_it: At,
    /// a compute-line cell, used to pick the network for a training run
    pub compute_cell: At,
    /// the belt cell feeding the assembler
    pub assembler_input: At,
}

pub const BASIC_LINE: BasicLine = BasicLine {
    coal_mine: at(2, 2),
    generator_a: at(6, 2),
    generator_b: at(3, 6),
    data_mine: at(10, 9),
    server: at(14, 6),
    coder: at(14, 9),
    reviewer: at(16, 9),
    trash: at(16, 12),
    assembler: at(19, 8),
    ship_it: at(24, 9),
    compute_cell: at(15, 8),
    assembler_input: at(18, 9),
};

/// The "first hour" line from the design doc: coal mine feeding 2 generators, data mine, server,
/// coder, reviewer, assembler and the shipping dock.
pub fn basic_line_actions(opts: &BasicLineOptions) -> Vec<Action> {
    use MachineType as M;
    let l = &BASIC_LINE;
    let mut a = vec![];
    // Coal: the mine has two output ports on its east side, it alternates between their belts.
    a.push(place(M::CoalMine, l.coal_mine, E));
    a.extend(belts(&[(4, 2, E), (5, 2, E)]));
    a.push(place(M::Generator, l.generator_a, E));
    a.extend(belts(&[(4, 3, S), (4, 4, S), (4, 5, S)]));
    a.push(place(M::Generator, l.generator_b, S));
    // Power: each line touches a power port. A spur from generator A down to a trunk along row 8.
    a.extend(line(LineType::PowerLine, 8, 2, 8, 7));
    a.extend(line(LineType::PowerLine, 3, 8, 18, 8));
    // Data and compute.
    a.push(place(M::DataMine, l.data_mine, E));
    a.push(place(M::Server, l.server, E));
    a.extend(line(LineType::ComputeLine, 13, 8, 17, 8));
    a.extend(belts(&[(12, 9, E), (13, 9, E)]));
    a.push(place_model(
        M::Coder,
        l.coder,
        E,
        opts.coder_model.as_deref().unwrap_or("1.0"),
    ));
    a.extend(belts(&[(15, 9, E)]));
    if opts.reviewer.unwrap_or(true) {
        a.push(place_model(
            M::Reviewer,
            l.reviewer,
            E,
            opts.reviewer_model.as_deref().unwrap_or("1.0"),
        ));
        // Rejects leave by the reviewer's reject port (south when facing east).
        a.extend(belts(&[(16, 10, S), (16, 11, S)]));
        a.push(place(M::Trash, l.trash, S));
    } else {
        a.extend(belts(&[(16, 9, E)]));
    }
    a.extend(belts(&[(17, 9, E), (18, 9, E)]));
    a.push(place(M::ProductStudio, l.assembler, E));
    a.extend(belts(&[(22, 9, E), (23, 9, E)]));
    a.push(place(M::ShipIt, l.ship_it, E));
    a
}

pub fn basic_line(opts: &BasicLineOptions) -> Sim {
    let mut sim = Sim::create(opts.seed.unwrap_or(42), CreateOptions::default());
    for m in &opts.unlock {
        let st = sim.state_mut();
        if !st.model_unlocked(m) {
            st.unlocked_models.push(m.clone());
            st.stats.shipped_since.insert(m.clone(), 0);
        }
    }
    for a in basic_line_actions(opts) {
        sim.queue(a);
    }
    sim.apply_pending();
    sim
}

// ------------------------------------------------------------------ the Garage: people only

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GarageLine {
    pub reception: At,
    pub product_owner: At,
    pub design_studio: At,
    pub office: At,
    pub second_office: At,
    pub trash: At,
    pub assembler: At,
    pub ship_it: At,
}

pub const GARAGE_LINE: GarageLine = GarageLine {
    reception: at(0, 3),
    product_owner: at(3, 3),
    design_studio: at(6, 3),
    office: at(9, 3),
    second_office: at(9, 7),
    trash: at(9, 1),
    assembler: at(13, 3),
    ship_it: at(17, 4),
};

#[derive(Clone, Debug, Default)]
pub struct GarageLineOptions {
    pub seed: Option<u32>,
    /// Some(false) leaves out the trash: bugs pile up and the office stops
    pub trash: Option<bool>,
    /// how good everybody is; juniors if left out
    pub level: Option<Level>,
    /// a second office shares the stories of the design studio
    pub two_offices: bool,
}

/// The Garage from the design doc ("The first line"): what a client asks for is written down, drawn, written
/// in code, put together and shipped, and somebody is hired for every room on the way.
pub fn garage_line_actions(opts: &GarageLineOptions) -> Vec<Action> {
    use MachineType as M;
    let g = &GARAGE_LINE;
    let level = opts.level.unwrap_or(Level::Junior);
    let mut a = vec![place(M::Reception, g.reception, E)];
    a.extend(belts(&[(2, 3, E)]));
    a.push(place(M::ProductOwner, g.product_owner, E));
    a.extend(belts(&[(5, 3, E)]));
    a.push(place(M::DesignStudio, g.design_studio, E));
    a.extend(belts(&[(8, 3, E)]));
    a.push(place(M::Office, g.office, E));
    // Code: east into the product studio, with room for a review on the way, then the shipping dock.
    a.extend(belts(&[(10, 3, E), (11, 3, E), (12, 3, E)]));
    a.push(place(M::ProductStudio, g.assembler, E));
    a.extend(belts(&[(16, 4, E)]));
    a.push(place(M::ShipIt, g.ship_it, E));
    a.extend([g.product_owner, g.design_studio, g.office].map(|p| hire(p, level)));
    if opts.trash.unwrap_or(true) {
        // Bugs leave the office north.
        a.extend(belts(&[(9, 2, N)]));
        a.push(place(M::Trash, g.trash, N));
    }
    if opts.two_offices {
        a.extend(second_office_actions(level));
    }
    a
}

/// A second office south of the first one, on the other output port of the design studio.
pub fn second_office_actions(level: Level) -> Vec<Action> {
    use MachineType as M;
    let mut a = belts(&[(8, 4, S), (8, 5, S), (8, 6, S), (8, 7, E)]);
    a.push(place(M::Office, GARAGE_LINE.second_office, E));
    a.extend(belts(&[(10, 7, N), (10, 6, N), (10, 5, N), (10, 4, N), (9, 6, N)]));
    a.push(place(M::Trash, at(9, 5), N));
    a.push(hire(GARAGE_LINE.second_office, level));
    a
}

/// Where the research line of the Garage stands: an R&D lab, an office that reviews and one that researches.
pub const RESEARCH_LINE: [At; 3] = [at(0, 6), at(3, 7), at(5, 7)];

pub fn research_line_actions(level: Level) -> Vec<Action> {
    use MachineType as M;
    let [lab, review, research] = RESEARCH_LINE;
    let mut a = vec![place(M::Lab, lab, E)];
    a.extend(belts(&[(2, 7, E), (4, 7, E)]));
    a.extend(set_to(M::Office, review, E, "researchReview"));
    a.extend(set_to(M::Office, research, E, "research"));
    a.extend(RESEARCH_LINE.map(|p| hire(p, level)));
    a
}

pub fn garage_line(opts: &GarageLineOptions) -> Sim {
    let mut sim = Sim::create(opts.seed.unwrap_or(42), CreateOptions::default());
    for a in garage_line_actions(opts) {
        sim.queue(a);
    }
    sim.apply_pending();
    sim
}

// ------------------------------------------------------------------ Seed: AI features

/// Where the Garage line's AI feature add-on stands: in the office hall, through the gate.
pub const AI_LAB: At = at(30, 4);
const AI_SHIP_IT: At = at(34, 4);

/// What a player adds to the Garage line after the Seed round, in the office hall next door: an AI lab
/// between the product studio and the shipping dock, with a generator and a server of its own.
pub fn seed_addition_actions() -> Vec<Action> {
    let mut a = seed_power_actions();
    a.extend(seed_lab_actions());
    a
}

/// The first power and compute of the company, in the office hall.
pub fn seed_power_actions() -> Vec<Action> {
    use MachineType as M;
    let mut a = vec![place(M::CoalMine, at(24, 9), E), place(M::Generator, at(27, 9), E), place(M::Server, at(32, 8), E)];
    a.extend(belts(&[(26, 9, E)]));
    a.extend(line(LineType::PowerLine, 29, 10, 32, 10));
    a.extend(line(LineType::PowerLine, 30, 6, 30, 9));
    a.extend(line(LineType::ComputeLine, 31, 10, 33, 10));
    a.extend(line(LineType::ComputeLine, 31, 6, 31, 9));
    a
}

/// Power and compute through the gate, to both offices of the Garage.
pub fn garage_supply_actions() -> Vec<Action> {
    let mut a = vec![];
    for (kind, x) in [(LineType::PowerLine, 29), (LineType::ComputeLine, 30)] {
        a.extend(line(kind, 9, 6, x, 6));
        a.extend(line(kind, 12, 2, 12, 5));
        a.extend(line(kind, 9, 2, 11, 2));
    }
    a
}

/// The AI lab, where the features of the Garage go from now on.
pub fn seed_lab_actions() -> Vec<Action> {
    use MachineType as M;
    let old = ActionKind::Remove { x: GARAGE_LINE.ship_it.x, y: GARAGE_LINE.ship_it.y, layer: None };
    let mut a = vec![Action::new(old), place(M::AiLab, AI_LAB, E), place(M::ShipIt, AI_SHIP_IT, E)];
    a.extend(belts(&(GARAGE_LINE.ship_it.x..AI_LAB.x).map(|x| (x, 4, E)).collect::<Vec<_>>()));
    a.extend(belts(&[(32, 4, E), (33, 4, E)]));
    a
}

/// Two more generators and a server, in the corner of the hall, on the networks of the first ones.
pub fn hall_corner_actions() -> Vec<Action> {
    use MachineType as M;
    let mut a = vec![place(M::CoalMine, at(23, 14), E)];
    a.extend(belts(&[(25, 14, E), (25, 15, S), (25, 16, S), (25, 17, E)]));
    a.push(place(M::Generator, at(26, 14), E));
    a.push(place(M::Generator, at(26, 17), E));
    a.push(place(M::Server, at(30, 15), E));
    a.extend(line(LineType::PowerLine, 28, 11, 28, 18));
    a.extend(line(LineType::PowerLine, 29, 11, 29, 11));
    a.extend(line(LineType::PowerLine, 29, 17, 30, 17));
    a.extend(line(LineType::ComputeLine, 31, 17, 32, 17));
    a.extend(line(LineType::ComputeLine, 32, 11, 32, 16));
    a.extend(line(LineType::ComputeLine, 31, 11, 31, 11));
    a
}

/// A review room in the code belt of the Garage, with a senior in it.
pub const GARAGE_REVIEW: At = at(11, 3);
pub fn garage_review_actions() -> Vec<Action> {
    let desk = GARAGE_REVIEW;
    let mut a = remove_belts(&[(desk.x, desk.y)]);
    a.push(place(MachineType::SeniorDesk, desk, E));
    a.extend(belts(&[(11, 4, S)]));
    a.push(place(MachineType::Trash, at(11, 5), S));
    a.push(hire(desk, Level::Senior));
    a
}

/// A demo room before the first AI lab.
pub fn garage_demo_actions() -> Vec<Action> {
    let mut a = remove_belts(&[(26, 4), (27, 4)]);
    a.push(place(MachineType::DemoRoom, at(26, 4), E));
    a.extend(belts(&[(27, 6, S)]));
    a.push(place(MachineType::Trash, at(27, 7), S));
    a
}

/// The Garage line with an AI lab: it ships AI features.
pub fn seed_line(seed: u32) -> Sim {
    let mut sim = garage_line(&GarageLineOptions { seed: Some(seed), ..Default::default() });
    for a in seed_addition_actions() {
        sim.queue(a);
    }
    sim.apply_pending();
    sim
}

// ------------------------------------------------------------------ Series A: people and AI together

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeriesALine {
    pub reception: At,
    pub product_owner: At,
    pub design_studio: At,
    pub copilot_desk: At,
    pub senior_desk: At,
    pub trash: At,
    pub assembler: At,
    pub ship_it: At,
    pub coal_mine: At,
    pub generator: At,
    pub server: At,
}

pub const SERIES_A_LINE: SeriesALine = SeriesALine {
    reception: at(0, 1),
    product_owner: at(3, 1),
    design_studio: at(3, 3),
    copilot_desk: at(6, 6),
    senior_desk: at(15, 6),
    trash: at(15, 9),
    assembler: at(17, 5),
    ship_it: at(22, 6),
    coal_mine: at(0, 12),
    generator: at(3, 12),
    server: at(8, 10),
};

/// The line a player has around Series A (Design doc: "From humans to AI").
pub fn series_a_line_actions() -> Vec<Action> {
    use MachineType as M;
    let l = &SERIES_A_LINE;
    let mut a = reviewed_code_actions();
    a.push(place(M::ProductStudio, l.assembler, E));
    a.extend(belts(&[(20, 6, E), (21, 6, E)]));
    a.push(place(M::ShipIt, l.ship_it, E));
    a.extend(copilot_supply_actions());
    a
}

/// From the client to a Copilot office and a review room: reviewed code blocks leave east on the belt at (16, 6).
fn reviewed_code_actions() -> Vec<Action> {
    use MachineType as M;
    let l = &SERIES_A_LINE;
    let mut a = vec![place(M::Reception, l.reception, E)];
    a.extend(belts(&[(2, 1, E)]));
    // Discovery takes its time and never gets a client wrong.
    a.extend(set_to(M::ProductOwner, l.product_owner, E, "discovery"));
    a.push(place(M::DesignStudio, l.design_studio, W));
    a.extend(belts(&[(5, 2, S), (5, 3, W)]));
    // Designed stories round into the Copilot office's west port.
    a.extend(belts(&[(2, 4, S), (2, 5, S), (2, 6, E), (3, 6, E), (4, 6, E), (5, 6, E)]));
    a.push(place(M::CopilotDesk, l.copilot_desk, E));
    // Bugs north into a trash.
    a.extend(belts(&[(6, 5, N)]));
    a.push(place(M::Trash, at(6, 4), N));
    // Code east into the review room; rejects south to a trash; reviewed code goes on.
    a.extend(belts(&(7..15).map(|x| (x, 6, E)).collect::<Vec<_>>()));
    a.push(place(M::SeniorDesk, l.senior_desk, E));
    a.extend(belts(&[(15, 7, S), (15, 8, S)]));
    a.push(place(M::Trash, l.trash, S));
    a.extend(belts(&[(16, 6, E)]));
    a.extend([l.product_owner, l.design_studio, l.copilot_desk, l.senior_desk].map(|p| hire(p, Level::Senior)));
    a
}

/// A generator and a server for the Copilot office.
fn copilot_supply_actions() -> Vec<Action> {
    use MachineType as M;
    let l = &SERIES_A_LINE;
    let mut a = vec![];
    // Coal into the generator; its power to the server and the Copilot office, the server's compute to the office.
    a.push(place(M::CoalMine, l.coal_mine, E));
    a.extend(belts(&[(2, 12, E)]));
    a.push(place(M::Generator, l.generator, E));
    a.push(place(M::Server, l.server, E));
    a.extend(line(LineType::PowerLine, 5, 13, 8, 13));
    a.extend(line(LineType::PowerLine, 8, 12, 8, 12));
    a.extend(line(LineType::PowerLine, 7, 5, 7, 12));
    a.extend(line(LineType::PowerLine, 6, 5, 6, 5));
    a.extend(line(LineType::ComputeLine, 9, 12, 9, 13));
    a.extend(line(LineType::ComputeLine, 7, 13, 8, 13));
    a.extend(line(LineType::ComputeLine, 7, 5, 7, 12));
    a.extend(line(LineType::ComputeLine, 6, 5, 6, 5));
    a
}

pub fn series_a_line(seed: u32) -> Sim {
    let mut sim = Sim::create(seed, CreateOptions::default());
    for a in series_a_line_actions() {
        sim.queue(a);
    }
    sim.apply_pending();
    sim
}

// ------------------------------------------------------------------ Series A and B: apps and platforms

/// Where the machines that make apps and platforms stand.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductLine {
    /// platforms only
    pub eval_bench: At,
    pub assembler: At,
    pub demo_room: At,
    pub ai_lab: At,
    pub integration_desk: At,
    pub app_studio: At,
    /// platforms only
    pub platform_team: At,
}

pub const PRODUCT_LINE: ProductLine = ProductLine {
    eval_bench: at(17, 5),
    assembler: at(22, 5),
    demo_room: at(26, 5),
    ai_lab: at(26, 2),
    integration_desk: at(22, 9),
    app_studio: at(30, 4),
    platform_team: at(36, 4),
};

/// The whole chain from the client to a round's product. Reviewed code is split between features, which their
/// client accepts before they get AI in them, and integrations; a second studio joins the two. With `platforms`, an eval bench tests the
/// code first, and its reports go to a third studio along with the apps.
pub fn product_line_actions(platforms: bool) -> Vec<Action> {
    let mut a = reviewed_code_actions();
    a.extend(copilot_supply_actions());
    a.extend(product_part_actions(platforms));
    a.extend(demo_actions());
    a
}

/// The chain from the reviewed code on: everything east of the people.
fn product_part_actions(platforms: bool) -> Vec<Action> {
    use MachineType as M;
    let l = &PRODUCT_LINE;
    let row = |y: i32, x0: i32, x1: i32| belts(&(x0..=x1).map(|x| (x, y, E)).collect::<Vec<_>>());
    let power = |x0, y0, x1, y1| line(LineType::PowerLine, x0, y0, x1, y1);
    let compute = |x0, y0, x1, y1| line(LineType::ComputeLine, x0, y0, x1, y1);
    let mut a = vec![];
    if platforms {
        a.push(place(M::EvalBench, l.eval_bench, E));
        a.extend(belts(&[(17, 7, S)]));
        a.push(place(M::Trash, at(17, 8), S));
        a.extend(row(6, 19, 19));
        // reports go over the top to the platform team
        a.extend(belts(&(1..=4).map(|y| (17, y, N)).collect::<Vec<_>>()));
        a.extend(row(0, 17, 34));
        a.extend(belts(&(0..=3).map(|y| (35, y, S)).collect::<Vec<_>>()));
        a.extend(belts(&[(35, 4, E)]));
        a.extend(power(18, 4, 21, 4));
        a.extend(power(21, 5, 21, 9));
        a.extend(compute(18, 7, 18, 7));
        a.extend(compute(18, 8, 26, 8));
    } else {
        a.extend(row(6, 17, 19));
    }
    a.push(place(M::Splitter, at(20, 6), E));
    // features, then AI features
    a.extend(row(6, 21, 21));
    a.push(place(M::ProductStudio, l.assembler, E));
    // past the place of the demo room, back over it into the AI lab, and round that to the app studio
    a.extend(row(6, 25, 27));
    a.extend(belts(&[(28, 6, N), (28, 5, N), (28, 4, N), (28, 3, W)]));
    a.push(place(M::AiLab, l.ai_lab, W));
    a.extend(belts(&[(25, 3, N), (25, 2, N), (25, 1, E), (26, 1, E), (27, 1, E), (28, 1, E)]));
    a.extend(belts(&[(29, 1, S), (29, 2, S), (29, 3, S), (29, 4, E)]));
    // code and data into integrations
    a.extend(belts(&[(20, 7, S), (20, 8, S)]));
    a.extend(row(9, 20, 21));
    a.push(place(M::DataMine, at(18, 11), E));
    a.extend(belts(&[(20, 11, N)]));
    a.extend(row(10, 20, 21));
    a.extend(set_to(M::ProductStudio, l.integration_desk, E, "integration"));
    a.extend(belts(&[(25, 10, N)]));
    a.extend(row(9, 25, 28));
    a.extend(belts(&[(29, 9, N), (29, 8, N), (29, 7, N), (29, 6, E)]));
    a.extend(set_to(M::ProductStudio, l.app_studio, E, "app"));
    if platforms {
        a.extend(row(5, 33, 35));
        a.extend(set_to(M::ProductStudio, l.platform_team, E, "platform"));
        a.extend(row(5, 39, 40));
        a.push(place(M::ShipIt, at(41, 5), E));
        a.extend(power(37, 7, 37, 11));
        a.extend(power(32, 11, 36, 11));
    } else {
        a.extend(row(5, 33, 34));
        a.push(place(M::ShipIt, at(35, 5), E));
    }
    // coal, two or three generators and two servers
    a.push(place(M::CoalMine, at(24, 12), E));
    a.extend(belts(&[(26, 12, E), (26, 13, S), (26, 14, S), (26, 15, E)]));
    a.push(place(M::Generator, at(27, 12), E));
    a.push(place(M::Generator, at(27, 15), E));
    if platforms {
        a.push(place(M::CoalMine, at(24, 18), E));
        a.extend(row(18, 26, 26));
        a.push(place(M::Generator, at(27, 18), E));
        a.push(place(M::Server, at(33, 16), E));
        a.extend(power(29, 17, 29, 19));
        a.extend(power(30, 18, 33, 18));
        a.extend(compute(34, 18, 35, 18));
        a.extend(compute(35, 15, 35, 17));
    }
    a.push(place(M::Server, at(33, 12), E));
    a.extend(power(29, 12, 29, 16));
    a.extend(power(30, 14, 33, 14));
    a.extend(power(21, 11, 21, 12));
    a.extend(power(22, 12, 23, 12));
    a.extend(power(23, 13, 23, 14));
    a.extend(power(24, 14, 28, 14));
    a.extend(power(25, 11, 31, 11));
    a.extend(power(18, 10, 21, 10));
    a.extend(power(28, 1, 28, 10));
    a.extend(power(27, 1, 27, 1));
    a.extend(power(31, 7, 31, 10));
    a.extend(compute(34, 14, 35, 14));
    a.extend(compute(35, 9, 35, 13));
    a.extend(compute(27, 8, 35, 8));
    a.extend(compute(29, 1, 29, 7));
    a.extend(compute(26, 1, 28, 1));
    a
}

/// The demo room of the line above, between its product studio and its AI lab.
fn demo_actions() -> Vec<Action> {
    let mut a = remove_belts(&[(26, 6), (27, 6), (28, 6)]);
    a.push(place(MachineType::DemoRoom, PRODUCT_LINE.demo_room, E));
    a.extend(belts(&[(27, 7, W)]));
    a.push(place(MachineType::Trash, at(26, 7), W));
    a
}

/// The line of Series A that makes apps, or of Series B that makes platforms.
pub fn product_line(seed: u32, platforms: bool) -> Sim {
    let mut sim = Sim::create(seed, CreateOptions::default());
    for a in product_line_actions(platforms) {
        sim.queue(a);
    }
    sim.apply_pending();
    sim
}

// ------------------------------------------------------------------ Series C: agent suites and the company

/// Where the machines of the company line stand.
pub struct CompanyLine {
    pub coder: At,
    /// takes the docs off the code belt
    pub filter_splitter: At,
    pub summarizer: At,
    pub reviewer: At,
    pub eval_bench: At,
    pub integration_desk: At,
    pub app_studio: At,
    pub platform_team: At,
    pub fine_tuning_rig: At,
    pub boardroom: At,
    /// a compute-line cell, to pick the network for a training run
    pub compute: At,
}

pub const COMPANY_LINE: CompanyLine = CompanyLine {
    coder: at(6, 6),
    filter_splitter: at(8, 6),
    summarizer: at(5, 3),
    reviewer: at(10, 6),
    eval_bench: at(13, 5),
    integration_desk: at(19, 9),
    app_studio: at(26, 4),
    platform_team: at(34, 0),
    fine_tuning_rig: at(30, 0),
    boardroom: at(24, 0),
    compute: at(3, 12),
};

/// The whole chain in one line, from data to a company, with nobody in it. A coder on model 3.0 writes the
/// code and too many docs, which an alignment office turns back into its data. The code goes three ways: features
/// for the boardroom, AI features and integrations. Half of the apps go to the boardroom, the rest become
/// platforms, then agent suites. It goes up to two rows above y = 0.
pub fn company_line_actions() -> Vec<Action> {
    use MachineType as M;
    let l = &COMPANY_LINE;
    let row = |y: i32, x0: i32, x1: i32| belts(&(x0..=x1).map(|x| (x, y, E)).collect::<Vec<_>>());
    let column = |x: i32, y0: i32, y1: i32, dir: Dir| belts(&(y0..=y1).map(|y| (x, y, dir)).collect::<Vec<_>>());
    let mut a = vec![];
    // Data, some of it recycled, into the coder.
    a.push(place(M::DataMine, at(0, 5), E));
    a.push(place(M::DataMine, at(0, 8), E));
    a.extend(row(6, 2, 3));
    a.extend(row(8, 2, 3));
    a.extend(column(4, 7, 8, N));
    a.push(place(M::Merger, at(4, 6), E));
    a.extend(row(6, 5, 5));
    a.push(place_model(M::Coder, l.coder, E, "3.0"));
    // Code goes straight on; docs go up to the alignment office, and come back as data.
    a.extend(row(6, 7, 7));
    a.push(place(M::SmartSplitter, l.filter_splitter, E));
    a.push(Action::new(ActionKind::SetFilter {
        x: l.filter_splitter.x,
        y: l.filter_splitter.y,
        item: Some(ItemKind::Docs),
    }));
    a.extend(belts(&[(8, 5, N), (8, 4, W), (7, 4, W)]));
    a.push(place(M::AlignmentOffice, l.summarizer, W));
    a.extend(column(4, 4, 5, S));
    // Reviewed by an older model, then tested.
    a.extend(row(6, 9, 9));
    a.push(place_model(M::Reviewer, l.reviewer, E, "2.0"));
    a.extend(column(10, 7, 7, S));
    a.push(place(M::Trash, at(10, 8), S));
    a.extend(row(6, 11, 12));
    a.push(place(M::EvalBench, l.eval_bench, E));
    a.extend(column(13, 7, 7, S));
    a.push(place(M::Trash, at(13, 8), S));
    a.extend(row(6, 15, 15));
    a.push(place(M::Splitter, at(16, 6), E));
    // Straight on: features, accepted by the client, then AI features, for the apps. Data asks for exactly
    // what it gets, so the demo rooms send nothing back.
    a.extend(belts(&[(17, 6, N), (17, 5, E)]));
    a.push(place(M::ProductStudio, at(18, 3), E));
    a.extend(belts(&[(21, 4, N), (21, 3, E), (22, 3, S)]));
    a.push(place(M::DemoRoom, at(22, 4), S));
    a.extend(belts(&[(23, 6, W), (22, 6, W), (21, 6, S), (21, 7, E)]));
    a.push(place(M::AiLab, at(22, 7), E));
    a.extend(belts(&[(24, 7, N), (24, 6, N), (24, 5, E), (25, 5, E)]));
    // South: integrations, for the apps.
    a.extend(column(16, 7, 8, S));
    a.extend(row(9, 16, 18));
    a.push(place(M::DataMine, at(15, 11), E));
    a.extend(belts(&[(17, 11, N), (17, 10, E), (18, 10, E)]));
    a.extend(set_to(M::ProductStudio, l.integration_desk, E, "integration"));
    a.extend(belts(&[(22, 10, N)]));
    a.extend(row(9, 22, 24));
    a.extend(column(25, 7, 9, N));
    a.extend(row(6, 25, 25));
    // North: features for the boardroom.
    a.extend(column(16, 2, 5, N));
    a.extend(row(1, 16, 17));
    a.push(place(M::ProductStudio, at(18, 0), E));
    a.extend(column(21, 0, 1, N));
    a.extend(row(-1, 21, 21));
    a.push(place(M::DemoRoom, at(22, -1), E));
    a.extend(row(-1, 24, 26));
    a.extend(belts(&[(27, -1, S), (27, 0, W)]));
    // Apps, to the boardroom and to the platform studio.
    a.extend(set_to(M::ProductStudio, l.app_studio, E, "app"));
    a.extend(row(5, 29, 29));
    a.push(place(M::Splitter, at(30, 5), E));
    a.extend(belts(&[(30, 4, N), (30, 3, W), (29, 3, W), (28, 3, W), (27, 3, N), (27, 2, W)]));
    a.extend(row(5, 31, 37));
    a.extend(column(38, 3, 5, N));
    a.extend(belts(&[(38, 2, W), (37, 2, W)]));
    // Eval reports, over the top of everything.
    a.extend(column(13, -1, 4, N));
    a.extend(row(-2, 13, 37));
    a.extend(column(38, -2, -1, S));
    a.extend(belts(&[(38, 0, W), (37, 0, W)]));
    // Back west: platforms, agent suites, and the board.
    a.extend(set_to(M::ProductStudio, l.platform_team, W, "platform"));
    a.extend(belts(&[(33, 1, W), (32, 1, W)]));
    a.extend(set_to(M::AiLab, l.fine_tuning_rig, W, "agentSuite"));
    a.extend(belts(&[(29, 1, W), (28, 1, W), (27, 1, W)]));
    a.push(place(M::Boardroom, l.boardroom, W));
    // Six servers in a row, and four coal mines with two generators each.
    for x in (4..=14).step_by(2) {
        a.push(place(M::Server, at(x, 14), E));
    }
    for (x, y) in [(4, 19), (4, 23), (12, 19), (12, 23)] {
        a.push(place(M::CoalMine, at(x, y), E));
        a.extend(belts(&[(x + 2, y, N), (x + 2, y - 1, E), (x + 2, y + 1, E)]));
        a.push(place(M::Generator, at(x + 3, y - 1), E));
        a.push(place(M::Generator, at(x + 3, y + 1), E));
    }
    // Power and compute share their way: along the servers, up the west side, and round the east.
    for kind in [LineType::PowerLine, LineType::ComputeLine] {
        for (x0, y0, x1, y1) in [
            (3, 16, 17, 16),
            (3, 2, 3, 15),
            (4, 2, 6, 2),
            (4, 5, 11, 5),
            (17, 11, 17, 15),
            (18, 11, 18, 12),
            (19, 12, 22, 12),
            (22, 11, 27, 11),
            (22, 9, 23, 10),
            (27, 7, 27, 10),
            (28, 7, 29, 7),
            (29, 3, 29, 6),
            (28, -1, 28, 3),
            (25, -1, 27, -1),
            (29, -1, 35, -1),
        ] {
            a.extend(line(kind, x0, y0, x1, y1));
        }
    }
    let power = [(9, 17, 9, 25), (17, 17, 17, 25), (0, 4, 2, 4), (0, 7, 2, 7), (11, 4, 14, 4), (15, 10, 17, 10)];
    for (x0, y0, x1, y1) in power {
        a.extend(line(LineType::PowerLine, x0, y0, x1, y1));
    }
    a.extend(line(LineType::ComputeLine, 11, 6, 11, 7));
    a.extend(line(LineType::ComputeLine, 12, 7, 14, 7));
    a
}

/// A sandbox with every model up to the IPO trained and the company line at `(dx, dy)`.
pub fn company_line(seed: u32, dx: i32, dy: i32) -> Sim {
    let mut sim = Sim::create(seed, CreateOptions::default());
    for m in MAIN_MODELS {
        if !sim.state().model_unlocked(m.id) {
            sim.state_mut().unlocked_models.push(m.id.to_string());
        }
    }
    for a in moved(company_line_actions(), dx, dy) {
        sim.queue(a);
    }
    sim.apply_pending();
    sim
}

/// A sandbox on the campus, where every area is owned, with a layout already built. The other lines here
/// stand on an open map, for tests.
pub fn on_campus(seed: u32, actions: Vec<Action>) -> Sim {
    let mut sim = Sim::create(seed, CreateOptions { campus: true, ..CreateOptions::default() });
    for a in actions {
        sim.queue(a);
    }
    sim.apply_pending();
    sim
}

// ------------------------------------------------------------------ the campus, round by round

/// Row of the map where the upper floor starts.
const UP: i32 = LEVEL_ROWS;
/// Where the people part of the app line stands upstairs, and its product part down in the hall.
const PEOPLE_AT: (i32, i32) = (23, UP - 1);
const APPS_AT: (i32, i32) = (18, 3);
/// The lifts of the app and platform lines: code comes down, apps go up.
pub const CODE_LIFT: At = at(34, UP + 9);
pub const APP_LIFT: At = at(52, 8);

fn remove_belts(cells: &[(i32, i32)]) -> Vec<Action> {
    cells.iter().map(|&(x, y)| Action::new(ActionKind::Remove { x, y, layer: Some(RemoveLayer::Building) })).collect()
}

/// Series A on the campus, next to the AI features in the hall: people write and review code on the second
/// floor, a belt lift takes it down, and the hall makes apps of it. Risers bring power and compute up, from the
/// lines of `hall_corner_actions`.
pub fn campus_apps_actions() -> Vec<Action> {
    use MachineType as M;
    let mut a = reviewed_code_actions();
    // the code turns back west to the lift, with room left for an eval bench on the way
    a.extend(belts(&[(17, 6, E), (18, 6, E)]));
    a.extend(belts(&(6..10).map(|y| (19, y, S)).collect::<Vec<_>>()));
    a.extend(belts(&(12..=19).rev().map(|x| (x, 10, W)).collect::<Vec<_>>()));
    for kind in [LineType::PowerLine, LineType::ComputeLine] {
        a.extend(line(kind, 7, 5, 7, 13));
        a.extend(line(kind, 6, 5, 6, 5));
    }
    a.push(place(M::PowerRiser, at(6, 13), E));
    a.push(place(M::ComputeRiser, at(8, 13), E));
    let mut a = moved(a, PEOPLE_AT.0, PEOPLE_AT.1);
    a.push(place(M::BeltLift, CODE_LIFT, W));
    // its exit faces the hall's splitter
    let exit = ActionKind::Rotate { x: CODE_LIFT.x, y: CODE_LIFT.y - UP };
    a.extend([Action::new(exit.clone()), Action::new(exit)]);
    // both risers plug into the lines of the hall's corner
    a.extend(moved(product_part_actions(false), APPS_AT.0, APPS_AT.1));
    a
}

/// The demo room of the app line in the hall, once there are demo rooms.
pub fn campus_demo_actions() -> Vec<Action> {
    moved(demo_actions(), APPS_AT.0, APPS_AT.1)
}

/// The review room of the second floor, and power and compute for the agent that takes it over.
pub const UPSTAIRS_REVIEW: At = at(PEOPLE_AT.0 + 15, PEOPLE_AT.1 + 6);
pub fn upstairs_review_supply_actions() -> Vec<Action> {
    let lines = LineType::ALL.into_iter().flat_map(|kind| line(kind, 8, 5, 15, 5)).collect();
    moved(lines, PEOPLE_AT.0, PEOPLE_AT.1)
}

/// A support desk in the annex, with somebody in both of its posts. Bugs and new ideas go to the trash.
pub fn support_actions(level: Level) -> Vec<Action> {
    use MachineType as M;
    let mut a = vec![place(M::SupportDesk, at(14, 14), E), hire(at(14, 14), level), hire(at(14, 14), level)];
    for y in [14, 15] {
        a.extend(belts(&[(16, y, E)]));
        a.push(place(M::Trash, at(17, y), E));
    }
    moved(a, 64, UP)
}

/// Series B on the campus: an eval bench tests the code upstairs, and its reports and the apps cross belt
/// bridges to a platform studio in the annex, which a trunk line powers.
pub fn campus_platforms_actions() -> Vec<Action> {
    use MachineType as M;
    let row = |y: i32, x0: i32, x1: i32| belts(&(x0..=x1).map(|x| (x, y, E)).collect::<Vec<_>>());
    let (px, py) = PEOPLE_AT;
    let mut a = remove_belts(&[(17 + px, 6 + py), (18 + px, 6 + py)]);
    let mut upstairs = vec![place(M::EvalBench, at(17, 5), E), place(M::Trash, at(17, 8), S)];
    upstairs.extend(belts(&[(17, 7, S)]));
    upstairs.extend(row(4, 17, 30));
    upstairs.push(place(M::BeltBridge, at(31, 4), E));
    upstairs.push(place(M::PowerTrunk, at(31, 12), E));
    upstairs.extend(line(LineType::PowerLine, 8, 12, 30, 12));
    upstairs.extend(line(LineType::PowerLine, 20, 4, 20, 11));
    upstairs.extend(line(LineType::PowerLine, 18, 4, 19, 4));
    upstairs.extend(line(LineType::ComputeLine, 8, 11, 18, 11));
    upstairs.extend(line(LineType::ComputeLine, 18, 7, 18, 10));
    a.extend(moved(upstairs, px, py));
    // the apps go up and across instead of being sold
    a.extend(remove_belts(&[(53, 8), (52, 8)]));
    a.push(place(M::BeltLift, APP_LIFT, E));
    a.extend(row(APP_LIFT.y + UP, 53, 53));
    a.push(place(M::BeltBridge, at(54, APP_LIFT.y + UP), E));
    // the annex
    let mut annex = row(3, 1, 1);
    annex.extend(belts(&[(2, 3, S), (2, 4, S), (2, 5, E), (3, 5, E)]));
    annex.extend(belts(&[(1, 8, E), (2, 8, N), (2, 7, E), (3, 7, E)]));
    annex.extend(set_to(M::ProductStudio, at(4, 5), E, "platform"));
    annex.extend(row(6, 7, 8));
    annex.push(place(M::ShipIt, at(9, 6), E));
    annex.extend(line(LineType::PowerLine, 1, 11, 5, 11));
    annex.extend(line(LineType::PowerLine, 5, 8, 5, 10));
    a.extend(moved(annex, 64, UP));
    a
}

/// Where the end of the company line stands in the annex, and the shipping dock that the boardroom replaces.
const BOARD: (i32, i32) = (43, UP + 2);
const SUITES_DOCK: At = at(25, 0);

/// The boardroom of the company line, in the place of its shipping dock.
pub fn boardroom_actions() -> Vec<Action> {
    let dock = ActionKind::Remove { x: SUITES_DOCK.x, y: SUITES_DOCK.y, layer: Some(RemoveLayer::Building) };
    moved(vec![Action::new(dock), place(MachineType::Boardroom, COMPANY_LINE.boardroom, W)], BOARD.0, BOARD.1)
}

/// Series C on the campus: the company line, over four areas. Code becomes apps on the second floor, the
/// annex makes the company, the hall generates the power, and three servers in the data center do the work of
/// six. The hall, the second floor and the annex must be empty. A shipping dock takes the agent suites until
/// there is a board to show them to (`boardroom_actions`).
pub fn campus_company_actions() -> Vec<Action> {
    use MachineType as M;
    const MAIN: (i32, i32) = (23, UP + 2);
    let row = |y: i32, x0: i32, x1: i32| belts(&(x0..=x1).map(|x| (x, y, E)).collect::<Vec<_>>());
    let (mut main, mut board, mut plant) = (vec![], vec![], vec![]);
    for a in company_line_actions() {
        let (x, y, ty) = match &a.kind {
            ActionKind::Place { x, y, ty, .. } => (*x, *y, Some(*ty)),
            ActionKind::SetFilter { x, y, .. } | ActionKind::SetRecipe { x, y, .. } => (*x, *y, None),
            other => unreachable!("the company line has no {other:?}"),
        };
        let is_line = ty.is_some_and(|t| matches!(t, EntityType::Line(_)));
        if y >= 17 {
            plant.push(a);
        } else if ty == Some(M::Server.into()) || ((21..24).contains(&x) && (-1..=1).contains(&y) && !is_line) {
            // the servers move out, and the features take a bridge
        } else if x >= 30 || (x >= 24 && y <= 3) || (is_line && x >= 28 && y <= 7) {
            board.push(a);
        } else {
            main.push(a);
        }
    }
    // three belts, power and compute cross to the annex
    main.extend(row(-2, 24, 30));
    main.extend(row(1, 21, 24));
    main.push(place(M::DemoRoom, at(25, 1), E));
    main.extend(row(1, 27, 30));
    main.extend(row(5, 30, 30));
    for y in [-2, 1, 5] {
        main.push(place(M::BeltBridge, at(31, y), E));
    }
    main.push(place(M::PowerTrunk, at(31, 9), E));
    main.extend(line(LineType::PowerLine, 28, 9, 30, 9));
    main.push(place(M::ComputeTrunk, at(31, 10), E));
    main.extend(line(LineType::ComputeLine, 28, 10, 30, 10));
    main.push(place(M::PowerRiser, at(9, 17), E));
    main.push(place(M::ComputeRiser, at(11, 17), E));
    board.retain(|a| !matches!(a.kind, ActionKind::Place { ty: EntityType::Machine(M::Boardroom), .. }));
    board.push(place(M::ShipIt, SUITES_DOCK, W));
    let mut a = moved(main, MAIN.0, MAIN.1);
    a.extend(moved(board, BOARD.0, BOARD.1));
    let mut annex = row(0, 1, 2);
    annex.extend(belts(&[(1, 3, N), (1, 2, N), (1, 1, E), (2, 1, E)]));
    annex.extend(row(7, 1, 8));
    annex.extend(line(LineType::PowerLine, 1, 11, 7, 11));
    annex.extend(line(LineType::PowerLine, 7, 10, 7, 10));
    annex.extend(line(LineType::ComputeLine, 1, 12, 7, 12));
    annex.extend(line(LineType::ComputeLine, 7, 10, 7, 11));
    a.extend(moved(annex, 64, UP));
    // the hall: four coal mines, eight generators, and the way to the data center under the yard
    a.extend(moved(plant, 23, -14));
    a.extend(line(LineType::PowerLine, 32, 12, 40, 12));
    a.extend(line(LineType::PowerLine, 32, 13, 32, 18));
    a.extend(line(LineType::PowerLine, 30, 18, 31, 18));
    a.extend(line(LineType::ComputeLine, 34, 18, 37, 18));
    a.push(place(M::PowerTrunk, at(30, 19), E));
    a.push(Action::new(ActionKind::Place { ty: M::ComputeTrunk.into(), x: 37, y: 19, dir: Some(E), model: None, tier: Some(1) }));
    a.extend(line(LineType::PowerLine, 30, 41, 30, 44));
    a.extend(line(LineType::PowerLine, 31, 44, 35, 44));
    a.extend(line(LineType::ComputeLine, 32, 44, 36, 44));
    a.extend(line(LineType::ComputeLine, 37, 41, 37, 44));
    for x in [31, 33, 35] {
        a.push(place(M::Server, at(x, 42), E));
    }
    a
}

/// What the last two rounds sell, at work in the campus yard: a turbine hall and a GPU hall feed an agent
/// swarm, and a manager agent hurries it and the reviewers next to it. The swarm writes more than one reviewer
/// reads, so a smart splitter calls in two more.
pub fn halls_line_actions() -> Vec<Action> {
    use MachineType as M;
    let run = |x: i32, y0: i32, y1: i32, dir: Dir| belts(&(y0..=y1).map(|y| (x, y, dir)).collect::<Vec<_>>());
    let row = |y: i32, x0: i32, x1: i32| belts(&(x0..=x1).map(|x| (x, y, E)).collect::<Vec<_>>());
    let mut a = vec![
        place(M::CoalMine, at(1, 1), E),
        place(M::CoalMine, at(1, 3), E),
        place(M::TurbineHall, at(5, 1), E),
        place(M::GpuHall, at(5, 8), E),
        place(M::DataMine, at(12, 8), E),
        place(M::Swarm, at(17, 8), E),
        place(M::Manager, at(20, 5), E),
        place(M::SmartSplitter, at(22, 8), E),
        place(M::Splitter, at(22, 10), S),
        place(M::ProductStudio, at(27, 7), E),
        place(M::DemoRoom, at(30, 9), S),
        place(M::ShipIt, at(30, 12), S),
    ];
    for y in [8, 10, 12] {
        a.push(place(M::Reviewer, at(24, y), E));
        a.extend(row(y + 1, 24, 24));
        a.push(place(M::Trash, at(25, y + 1), E));
    }
    // coal, from two mines on two belts
    a.extend(row(1, 3, 4));
    a.extend(row(2, 3, 4));
    a.extend(run(3, 3, 3, N));
    // data in, code out, and past the first reviewer when there is too much of it
    a.extend(row(8, 14, 16));
    a.extend(row(9, 14, 16));
    a.extend(row(8, 19, 21));
    a.extend(row(8, 23, 23));
    a.extend(run(22, 9, 9, S));
    a.extend(row(10, 23, 23));
    a.extend(run(22, 11, 11, S));
    a.extend(row(12, 22, 23));
    // what was approved, to the assembler
    a.extend(row(8, 25, 26));
    a.extend(row(10, 25, 25));
    a.extend(row(12, 25, 25));
    a.extend(run(26, 9, 12, N));
    a.extend(belts(&[(30, 8, S), (31, 11, S)]));
    for (x0, y0, x1, y1) in [(8, 3, 8, 7), (4, 7, 7, 7), (4, 8, 4, 11), (5, 11, 5, 11), (9, 7, 24, 7), (15, 8, 15, 10), (16, 10, 17, 10), (23, 8, 23, 11), (24, 9, 24, 9), (24, 11, 24, 11)] {
        a.extend(line(LineType::PowerLine, x0, y0, x1, y1));
    }
    for (x0, y0, x1, y1) in [(7, 11, 18, 11), (18, 10, 19, 10), (19, 7, 19, 9), (20, 7, 24, 7), (23, 8, 23, 11), (24, 9, 24, 9), (24, 11, 24, 11)] {
        a.extend(line(LineType::ComputeLine, x0, y0, x1, y1));
    }
    let yard = area("campus-yard").expect("the campus has a yard");
    moved(a, yard.x, yard.row())
}

/// After the IPO, in the campus yard: a swarm on `model`, a manager over it, and all three agents that make up
/// for a quirk in its belts, so that any later model can run here.
pub fn after_ipo_line_actions(model: &str) -> Vec<Action> {
    use MachineType as M;
    let mut a = vec![
        place(M::CoalMine, at(1, 1), E),
        place(M::CoalMine, at(1, 3), E),
        place(M::TurbineHall, at(5, 1), E),
        place(M::GpuHall, at(5, 8), E),
        place(M::DataMine, at(10, 8), E),
        place_model(M::Swarm, at(16, 8), E, model),
        place(M::Manager, at(19, 4), E),
        place(M::ProductStudio, at(28, 7), E),
        place(M::DemoRoom, at(30, 10), S),
        place(M::ShipIt, at(28, 12), W),
    ];
    for (x, recipe) in [(13, "signOff"), (19, "finish"), (22, "simplify")] {
        a.extend(set_to(M::AlignmentOffice, at(x, 8), E, recipe));
    }
    for y in [8, 11] {
        a.push(place_model(M::Reviewer, at(25, y), E, model));
        a.push(place(M::Trash, at(26, y + 1), E));
    }
    a.extend(belts(&[(3, 1, E), (4, 1, E), (3, 3, N), (3, 2, E), (4, 2, E)]));
    for x in [12, 15, 18, 21] {
        a.extend(belts(&[(x, 8, E), (x, 9, E)]));
    }
    a.extend(belts(&[(24, 8, E), (24, 9, S), (24, 10, S), (24, 11, E)]));
    a.extend(belts(&[(25, 9, E), (25, 12, E), (26, 8, E), (27, 8, E), (26, 11, E), (27, 11, N), (27, 10, N), (27, 9, N)]));
    a.extend(belts(&[(31, 8, S), (31, 9, S), (31, 12, W), (30, 12, W)]));
    for (x0, y0, x1, y1) in [(8, 3, 8, 7), (4, 7, 7, 7), (4, 8, 4, 11), (5, 11, 5, 11)] {
        a.extend(line(LineType::PowerLine, x0, y0, x1, y1));
    }
    a.extend(line(LineType::ComputeLine, 7, 11, 9, 11));
    for ty in [LineType::PowerLine, LineType::ComputeLine] {
        for (x0, y0, x1, y1) in [(9, 7, 25, 7), (9, 8, 9, 9), (9, 10, 25, 10), (19, 6, 20, 6)] {
            a.extend(line(ty, x0, y0, x1, y1));
        }
    }
    // the best compute lines: plain ones carry less than one hall supplies
    for a in &mut a {
        if let ActionKind::Place { ty: EntityType::Line(LineType::ComputeLine), tier, .. } = &mut a.kind {
            *tier = Some(COMPUTE_LINE_TIERS.len() as i64 - 1);
        }
    }
    let yard = area("campus-yard").expect("the campus has a yard");
    moved(a, yard.x, yard.row())
}

/// A sandbox campus after the IPO, with the models up to `model` trained and the line above running it, on two
/// GPU halls and the upgrades that feed them: an over-engineer needs both.
pub fn after_ipo_line(seed: u32, model: &str) -> Sim {
    let mut sim = on_campus(seed, vec![]);
    let st = sim.state_mut();
    let trained = MODELS.iter().take(model_order(model) as usize + 1);
    st.unlocked_models = trained.map(|m| m.id.to_string()).collect();
    st.completed_research = RESEARCH.iter().filter(|r| st.model_unlocked(r.unlocks_model)).map(|r| r.id.to_string()).collect();
    st.milestones_reached = MILESTONES.iter().map(|m| m.index).collect();
    for upgrade in ["gpu-cluster", "turbo-generators"] {
        sim.queue(ActionKind::Buy { upgrade: upgrade.into() });
    }
    let yard = area("campus-yard").expect("the campus has a yard");
    let best = Some(COMPUTE_LINE_TIERS.len() as i64 - 1);
    let mut second = vec![place(MachineType::GpuHall, at(1, 8), E)];
    second.extend(line(LineType::PowerLine, 1, 11, 4, 11));
    second.extend((3..=7).map(|x| Action::new(ActionKind::Place { ty: LineType::ComputeLine.into(), x, y: 11, dir: None, model: None, tier: best })));
    for a in after_ipo_line_actions(model).into_iter().chain(moved(second, yard.x, yard.row())) {
        sim.queue(a);
    }
    sim.apply_pending();
    sim
}

/// A sandbox campus with every model up to the IPO trained and `actions` built.
pub fn trained_campus(seed: u32, actions: Vec<Action>) -> Sim {
    let mut sim = on_campus(seed, vec![]);
    sim.state_mut().unlocked_models = MAIN_MODELS.iter().map(|m| m.id.to_string()).collect();
    for a in actions {
        sim.queue(a);
    }
    sim.apply_pending();
    sim
}

/// The same actions somewhere else on the map.
pub fn moved(actions: Vec<Action>, dx: i32, dy: i32) -> Vec<Action> {
    let shift = |mut a: Action| {
        match &mut a.kind {
            ActionKind::Place { x, y, .. } | ActionKind::Remove { x, y, .. } | ActionKind::SetFilter { x, y, .. } | ActionKind::SetRecipe { x, y, .. } | ActionKind::Hire { x, y, .. } | ActionKind::Rotate { x, y } => {
                *x += dx;
                *y += dy;
            }
            other => panic!("a layout is built with place, remove, rotate, filter, recipe and hire actions, not {other:?}"),
        }
        a
    };
    actions.into_iter().map(shift).collect()
}

/// A merger, a smart splitter and a splitter at work: coal, research papers and client requests share one belt, the
/// coal is picked off it, and the rest is dealt out.
pub fn junction_line_actions() -> Vec<Action> {
    use MachineType as M;
    let mut a = vec![
        place(M::CoalMine, at(1, 3), E),
        place(M::Lab, at(1, 6), E),
        hire(at(1, 6), Level::Staff),
        hire(at(1, 6), Level::Staff),
        place(M::Reception, at(1, 9), E),
        place(M::Merger, at(7, 7), E),
        place(M::SmartSplitter, at(10, 7), E),
        Action::new(ActionKind::SetFilter { x: 10, y: 7, item: Some(ItemKind::Coal) }),
        place(M::Splitter, at(13, 7), E),
    ];
    for x in 3..7 {
        a.extend(belts(&[(x, 4, E), (x, 7, E), (x, 9, E)]));
    }
    a.extend(belts(&[(7, 4, S), (7, 5, S), (7, 6, S), (7, 9, N), (7, 8, N)]));
    a.extend(belts(&[(8, 7, E), (9, 7, E), (11, 7, E), (12, 7, E)]));
    a.extend(belts(&[(10, 6, N), (13, 6, N), (14, 7, E), (13, 8, S)]));
    for (x, y) in [(10, 5), (13, 5), (15, 7), (13, 9)] {
        a.push(place(M::Trash, at(x, y), N));
    }
    a
}

pub fn junction_line(seed: u32) -> Sim {
    let a = junction_line_actions();
    let mut sim = Sim::create(seed, CreateOptions::default());
    for action in a {
        sim.queue(action);
    }
    sim.apply_pending();
    sim
}

/// Copies of the basic line stacked 12 rows apart: a mid-size factory (5 copies ≈ 225 entities)
/// for scale tests and the benchmark.
pub fn big_factory(seed: u32, copies: i32) -> Sim {
    let mut sim = Sim::create(seed, CreateOptions::default());
    for copy in 0..copies {
        for mut a in basic_line_actions(&BasicLineOptions::default()) {
            if let ActionKind::Place { y, .. } = &mut a.kind {
                *y += copy * 12;
            }
            sim.queue(a);
        }
    }
    sim.apply_pending();
    sim
}

// ------------------------------------------------------------------ the shops of Runway Row

/// A line in a back room, drawn cell by cell, a string per row. Of `floor`: `>v<^` are belts, `D` a matching
/// desk, `B` a screening bot, `P` a reference phone, `X` a shredder, `S` a sorting tray and `J` a joining tray,
/// all of them facing east; `p` and `s` are a phone facing north and a sorting tray facing south; anything else
/// is free, or came with the room. Of `lines`: `p` is power, `c` compute, `b` both.
pub struct RoomPlan {
    pub floor: [&'static str; 8],
    pub lines: [&'static str; 8],
}

/// What the bot doubts goes to two phones, and what they confirm joins the rest again.
pub const DOUBTED_TO_PHONES: RoomPlan = RoomPlan {
    floor: [
        "............",
        "............",
        ".>B>>>>>>D>.",
        "..v...^^.^..",
        "..>S>P^^.^..",
        "...v.>X^.^..",
        "...>>P>^.^..",
        ".....>X.....",
    ],
    lines: [
        "............",
        ".cbppppppp..",
        ".....p......",
        ".....p......",
        ".....p......",
        ".....p......",
        "............",
        "............",
    ],
};

/// The first one with a joining tray, so that every machine of the shop is in it: for the test map.
pub const ALL_THE_MACHINES: RoomPlan = RoomPlan {
    floor: [
        "............",
        "............",
        ".>B>>>J>>D>.",
        "..v...^^.^..",
        "..>S>P^^.^..",
        "...v.>X^.^..",
        "...>>P>^.^..",
        ".....>X.....",
    ],
    ..DOUBTED_TO_PHONES
};

/// One phone takes people straight from the in tray, so the bot reads fewer; it also helps out with the doubted.
pub const PHONE_BESIDE_THE_BOT: RoomPlan = RoomPlan {
    floor: [
        "............",
        "............",
        ".>S>B>>>>D>.",
        "..v.v...^^..",
        "..v<s>P>^^..",
        "..v...>X^^..",
        "..>P>>>>^^..",
        "...>X.......",
    ],
    lines: [
        "............",
        ".ccbbpppppp.",
        "...p..p.....",
        "...p..p.....",
        "...p........",
        "...p........",
        "............",
        "............",
    ],
};

/// The first one again, by somebody who was asked to be brief.
pub const DOUBTED_TO_PHONES_TIDY: RoomPlan = RoomPlan {
    floor: [
        "............",
        "............",
        ".>B>>>>>>D>.",
        "..vpvpv..^..",
        "..s^X^X..^..",
        "..>>>^...^..",
        ".........^..",
        "............",
    ],
    lines: [
        "............",
        ".cbppppppp..",
        "..p.p.......",
        "..p.p.......",
        "............",
        "............",
        "............",
        "............",
    ],
};

/// The actions that build `plan` in the back room of a shop, its bots on `model`.
pub fn room_actions(shop: &str, plan: &RoomPlan, model: &str) -> Vec<Action> {
    use MachineType as M;
    let room = &job(shop).expect("a shop in JOBS").room;
    let mut out = vec![];
    let cells = |rows: &[&'static str; 8]| {
        let all = rows.iter().enumerate().flat_map(|(y, row)| row.chars().enumerate().map(move |(x, c)| (at(room.x + x as i32, room.row() + y as i32), c)));
        all.collect::<Vec<_>>()
    };
    for (p, c) in cells(&plan.floor) {
        out.push(match c {
            '^' | '>' | 'v' | '<' => Action::place(EntityType::Belt, p.x, p.y, "^>v<".find(c).unwrap() as Dir),
            'D' => place(M::MatchingDesk, p, E),
            'B' => place_model(M::ScreeningBot, p, E, model),
            'P' => place(M::ReferencePhone, p, E),
            'p' => place(M::ReferencePhone, p, N),
            'X' => place(M::Shredder, p, E),
            'S' => place(M::SortingTray, p, E),
            's' => place(M::SortingTray, p, S),
            'J' => place(M::JoiningTray, p, E),
            _ => continue,
        });
    }
    for (p, c) in cells(&plan.lines) {
        for (ty, letters) in [(LineType::PowerLine, "pb"), (LineType::ComputeLine, "cb")] {
            if letters.contains(c) {
                out.push(Action::place(ty, p.x, p.y, E));
            }
        }
    }
    out
}

/// The empty campus of a company that just got to where the owner of `shop` asks for it.
pub fn shop_asks(seed: u32, shop: &str) -> Sim {
    let mut sim = Sim::create(seed, CreateOptions { tutorial: false, campaign: true, campus: true });
    let def = job(shop).expect("a shop in JOBS");
    let st = sim.state_mut();
    st.milestones_reached = (1..=def.requires_milestone).collect();
    st.unlocked_models = vec!["1.0".into(), "2.0".into()];
    st.completed_research = vec!["train-2.0".into()];
    sim.step();
    sim
}

/// The same, with the job taken and nothing built for it.
pub fn shop_job(seed: u32, shop: &str) -> Sim {
    let mut sim = shop_asks(seed, shop);
    sim.queue(ActionKind::TakeJob { job: shop.into() });
    sim.step();
    sim
}
