//! Ready-made layouts for tests, the benchmark and the UIs: the design doc's "first hour" line, the
//! people-only Garage, a Series A line, the belt junctions, and a big factory for scale.

use serde::Serialize;

use crate::config::MODELS;
use crate::sim::{CreateOptions, Sim};
use crate::types::{Action, ActionKind, Dir, EntityType, ItemKind, LineType, MachineType};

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
    /// Some(false) builds the line without a reviewer (coder belts straight to the assembler)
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
/// coder, reviewer, assembler and Ship it.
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
    a.push(place(M::Assembler, l.assembler, E));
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
    pub university: At,
    pub product_owner: At,
    pub office: At,
    pub bug_bash: At,
    pub assembler: At,
    pub ship_it: At,
}

pub const GARAGE_LINE: GarageLine = GarageLine {
    university: at(0, 3),
    product_owner: at(0, 6),
    office: at(8, 4),
    bug_bash: at(5, 1),
    assembler: at(11, 3),
    ship_it: at(16, 4),
};

#[derive(Clone, Debug, Default)]
pub struct GarageLineOptions {
    pub seed: Option<u32>,
    /// Some(false) leaves out the bug bash: bugs pile up and the office stops
    pub bug_bash: Option<bool>,
}

/// The Garage from the design doc ("A new first phase built from people").
pub fn garage_line_actions(opts: &GarageLineOptions) -> Vec<Action> {
    use MachineType as M;
    let g = &GARAGE_LINE;
    let mut a = vec![];
    if opts.bug_bash.unwrap_or(true) {
        // Intermediates drop onto the junior belt into the office. Laid first: of two belts that
        // meet, the older one goes first. The other way round, juniors would keep the intermediates
        // out, the bug bash would stop taking bugs and the office would drown in them.
        a.extend(belts(&[(7, 2, S), (7, 3, S)]));
    }
    a.push(place(M::University, g.university, E));
    // Juniors: the university's lower port feeds the office along row 4.
    a.extend(belts(&[
        (2, 4, E),
        (3, 4, E),
        (4, 4, E),
        (5, 4, E),
        (6, 4, E),
        (7, 4, E),
    ]));
    a.push(place(M::Office, g.office, E));
    // User stories come into the office's south port.
    a.push(place(M::ProductOwner, g.product_owner, E));
    a.extend(belts(&[
        (2, 6, E),
        (3, 6, E),
        (4, 6, E),
        (5, 6, E),
        (6, 6, E),
        (7, 6, E),
        (8, 6, N),
        (8, 5, N),
    ]));
    // Code: east into the assembler, then Ship it.
    a.extend(belts(&[(9, 4, E), (10, 4, E)]));
    a.push(place(M::Assembler, g.assembler, E));
    a.extend(belts(&[(14, 4, E), (15, 4, E)]));
    a.push(place(M::ShipIt, g.ship_it, E));
    if opts.bug_bash.unwrap_or(true) {
        a.push(place(M::BugBash, g.bug_bash, E));
        // Juniors from the university's upper port, round into the bug bash's lower input.
        a.extend(belts(&[(2, 3, N), (2, 2, E), (3, 2, E), (4, 2, E)]));
        // Bugs leave the office north, loop over the top into the bug bash's upper input.
        a.extend(belts(&[
            (8, 3, N),
            (8, 2, N),
            (8, 1, N),
            (8, 0, W),
            (7, 0, W),
            (6, 0, W),
            (5, 0, W),
            (4, 0, S),
            (4, 1, E),
        ]));
    }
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
/// between the assembler and Ship it, with a generator and a server of its own.
pub fn seed_addition_actions() -> Vec<Action> {
    use MachineType as M;
    let mut a = vec![
        Action::new(ActionKind::Remove {
            x: GARAGE_LINE.ship_it.x,
            y: GARAGE_LINE.ship_it.y,
            layer: None,
        }),
        place(M::AiLab, AI_LAB, E),
        place(M::ShipIt, AI_SHIP_IT, E),
        place(M::CoalMine, at(24, 9), E),
        place(M::Generator, at(27, 9), E),
        place(M::Server, at(32, 8), E),
    ];
    a.extend(belts(&(16..AI_LAB.x).map(|x| (x, 4, E)).collect::<Vec<_>>()));
    a.extend(belts(&[(32, 4, E), (33, 4, E), (26, 9, E)]));
    a.extend(line(LineType::PowerLine, 29, 10, 32, 10));
    a.extend(line(LineType::PowerLine, 30, 6, 30, 9));
    a.extend(line(LineType::ComputeLine, 31, 10, 33, 10));
    a.extend(line(LineType::ComputeLine, 31, 6, 31, 9));
    a
}

/// The Garage line with an AI lab: it ships AI features.
pub fn seed_line(seed: u32) -> Sim {
    let mut sim = garage_line(&GarageLineOptions {
        seed: Some(seed),
        bug_bash: None,
    });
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
    pub university: At,
    pub product_owner: At,
    pub copilot_desk: At,
    pub bug_bash: At,
    pub coffee_machine: At,
    pub hackathon: At,
    pub senior_desk: At,
    pub trash: At,
    pub assembler: At,
    pub ship_it: At,
    pub coal_mine: At,
    pub generator: At,
    pub server: At,
}

pub const SERIES_A_LINE: SeriesALine = SeriesALine {
    university: at(0, 5),
    product_owner: at(0, 8),
    copilot_desk: at(6, 6),
    bug_bash: at(8, 2),
    coffee_machine: at(9, 4),
    hackathon: at(12, 2),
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
    a.push(place(M::Assembler, l.assembler, E));
    a.extend(belts(&[(20, 6, E), (21, 6, E)]));
    a.push(place(M::ShipIt, l.ship_it, E));
    a.extend(copilot_supply_actions());
    a
}

/// People, a Copilot office and a senior reviewer: reviewed code blocks leave east on the belt at (16, 6).
fn reviewed_code_actions() -> Vec<Action> {
    use MachineType as M;
    let l = &SERIES_A_LINE;
    let mut a = vec![];
    // Juniors: the university's lower port into the Copilot office's west port.
    a.push(place(M::University, l.university, E));
    a.extend(belts(&[(2, 6, E), (3, 6, E), (4, 6, E), (5, 6, E)]));
    a.push(place(M::CopilotDesk, l.copilot_desk, E));
    // User stories round into its south port.
    a.push(place(M::ProductOwner, l.product_owner, E));
    a.extend(belts(&[
        (2, 8, E),
        (3, 8, E),
        (4, 8, E),
        (5, 8, E),
        (6, 8, N),
        (6, 7, N),
    ]));
    // Bugs into the bug bash's lower input; juniors from the university's upper port into its upper one.
    a.push(place(M::BugBash, l.bug_bash, E));
    a.extend(belts(&[(6, 5, N), (6, 4, N), (6, 3, E), (7, 3, E)]));
    a.extend(belts(&[
        (2, 5, N),
        (2, 4, N),
        (2, 3, N),
        (2, 2, E),
        (3, 2, E),
        (4, 2, E),
        (5, 2, E),
        (6, 2, E),
        (7, 2, E),
    ]));
    // Intermediates and coffee into the hackathon.
    a.extend(belts(&[(10, 2, E), (11, 2, E)]));
    a.push(place(M::CoffeeMachine, l.coffee_machine, E));
    a.extend(belts(&[(11, 4, N), (11, 3, E)]));
    a.push(place(M::Hackathon, l.hackathon, E));
    // Seniors down into the senior reviewer's crew port (north). There are more than it needs, and with
    // nowhere to go they would hold up the hackathon, that the bug bash, and the office would drown in
    // bugs. So two splitters let one in five retire early, or all of them while the reviewer has enough.
    a.extend(belts(&[(14, 3, S), (14, 5, E), (15, 5, S)]));
    a.push(place(M::Splitter, at(14, 4), S));
    a.extend(belts(&[(15, 4, N)]));
    a.push(place(M::Splitter, at(15, 3), N));
    a.extend(belts(&[(16, 3, S), (16, 4, S), (16, 5, W)]));
    a.extend(belts(&[(15, 2, N)]));
    a.push(place(M::Trash, at(15, 1), N));
    // Code east into the senior reviewer; rejects south to a trash; reviewed code goes on. Two splitters
    // give up one block in five, or all of them while nobody reviews: a stopped office makes no bugs, so
    // no intermediates, no seniors, and the review would never start again.
    a.extend(belts(&[(7, 6, E), (8, 6, E)]));
    a.push(place(M::Splitter, at(9, 6), E));
    a.extend(belts(&[
        (10, 6, E),
        (11, 6, E),
        (12, 6, E),
        (13, 6, E),
        (14, 6, E),
    ]));
    a.extend(belts(&[(9, 7, S), (9, 8, E)]));
    a.push(place(M::Splitter, at(10, 8), E));
    a.extend(belts(&[(10, 7, N), (11, 8, N), (11, 7, N), (10, 9, S)]));
    a.push(place(M::Trash, at(10, 10), S));
    a.push(place(M::SeniorDesk, l.senior_desk, E));
    a.extend(belts(&[(15, 7, S), (15, 8, S)]));
    a.push(place(M::Trash, l.trash, S));
    a.extend(belts(&[(16, 6, E)]));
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
    pub ai_lab: At,
    pub integration_desk: At,
    pub app_studio: At,
    /// platforms only
    pub platform_team: At,
}

pub const PRODUCT_LINE: ProductLine = ProductLine {
    eval_bench: at(17, 5),
    assembler: at(22, 5),
    ai_lab: at(26, 5),
    integration_desk: at(22, 9),
    app_studio: at(30, 4),
    platform_team: at(36, 4),
};

/// The whole chain from people to a round's product. Reviewed code is split between features, which get
/// AI in them, and integrations; an app studio joins the two. With `platforms`, an eval bench tests the
/// code first, and its reports go to a platform team along with the apps.
pub fn product_line_actions(platforms: bool) -> Vec<Action> {
    use MachineType as M;
    let l = &PRODUCT_LINE;
    let row = |y: i32, x0: i32, x1: i32| belts(&(x0..=x1).map(|x| (x, y, E)).collect::<Vec<_>>());
    let power = |x0, y0, x1, y1| line(LineType::PowerLine, x0, y0, x1, y1);
    let compute = |x0, y0, x1, y1| line(LineType::ComputeLine, x0, y0, x1, y1);
    let mut a = reviewed_code_actions();
    a.extend(copilot_supply_actions());
    if platforms {
        a.push(place(M::EvalBench, l.eval_bench, E));
        a.extend(belts(&[(17, 7, S)]));
        a.push(place(M::Trash, at(17, 8), S));
        a.extend(row(6, 19, 19));
        // reports go over the top to the platform team
        a.extend(belts(&[(17, 4, N)]));
        a.extend(row(3, 17, 34));
        a.extend(belts(&[(35, 3, S), (35, 4, E)]));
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
    a.push(place(M::Assembler, l.assembler, E));
    a.extend(row(6, 25, 25));
    a.push(place(M::AiLab, l.ai_lab, E));
    a.extend(row(5, 28, 29));
    // code and data into integrations
    a.extend(belts(&[(20, 7, S), (20, 8, S)]));
    a.extend(row(9, 20, 21));
    a.push(place(M::DataMine, at(18, 11), E));
    a.extend(belts(&[(20, 11, N)]));
    a.extend(row(10, 20, 21));
    a.push(place(M::IntegrationDesk, l.integration_desk, E));
    a.extend(row(9, 24, 28));
    a.extend(belts(&[(29, 9, N), (29, 8, N), (29, 7, N), (29, 6, E)]));
    a.push(place(M::AppStudio, l.app_studio, E));
    if platforms {
        a.extend(row(5, 33, 35));
        a.push(place(M::PlatformTeam, l.platform_team, E));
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
    a.extend(power(21, 11, 31, 11));
    a.extend(power(18, 10, 21, 10));
    a.extend(power(26, 7, 26, 10));
    a.extend(power(31, 7, 31, 10));
    a.extend(compute(34, 14, 35, 14));
    a.extend(compute(35, 9, 35, 13));
    a.extend(compute(27, 8, 35, 8));
    a.extend(compute(27, 7, 27, 7));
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
    fine_tuning_rig: at(29, 0),
    boardroom: at(24, 0),
    compute: at(3, 12),
};

/// The whole chain in one line, from data to a company, with nobody in it. A coder on model 3.0 writes the
/// code and too many docs, which a summarizer turns back into its data. The code goes three ways: features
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
    // Code goes straight on; docs go up to the summarizer, and come back as data.
    a.extend(row(6, 7, 7));
    a.push(place(M::FilterSplitter, l.filter_splitter, E));
    a.push(Action::new(ActionKind::SetFilter {
        x: l.filter_splitter.x,
        y: l.filter_splitter.y,
        item: Some(ItemKind::Code),
    }));
    a.extend(belts(&[(8, 5, N), (8, 4, W), (7, 4, W)]));
    a.push(place(M::Summarizer, l.summarizer, W));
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
    // Straight on: features, then AI features, for the apps.
    a.extend(row(6, 17, 17));
    a.push(place(M::Assembler, at(18, 5), E));
    a.extend(row(6, 21, 21));
    a.push(place(M::AiLab, at(22, 5), E));
    a.extend(row(5, 24, 25));
    // South: integrations, for the apps.
    a.extend(column(16, 7, 8, S));
    a.extend(row(9, 16, 18));
    a.push(place(M::DataMine, at(15, 11), E));
    a.extend(belts(&[(17, 11, N), (17, 10, E), (18, 10, E)]));
    a.push(place(M::IntegrationDesk, l.integration_desk, E));
    a.extend(row(9, 21, 24));
    a.extend(column(25, 7, 9, N));
    a.extend(row(6, 25, 25));
    // North: features for the boardroom.
    a.extend(column(16, 2, 5, N));
    a.extend(row(1, 16, 17));
    a.push(place(M::Assembler, at(18, 0), E));
    a.extend(column(21, 0, 1, N));
    a.extend(row(-1, 21, 26));
    a.extend(belts(&[(27, -1, S), (27, 0, W)]));
    // Apps, to the boardroom and to the platform team.
    a.push(place(M::AppStudio, l.app_studio, E));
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
    a.push(place(M::PlatformTeam, l.platform_team, W));
    a.extend(belts(&[(33, 1, W), (32, 1, W)]));
    a.push(place(M::FineTuningRig, l.fine_tuning_rig, W));
    a.extend(belts(&[(28, 1, W), (27, 1, W)]));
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
            (18, 11, 27, 11),
            (22, 7, 23, 10),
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

/// A sandbox with every model trained and the company line at `(dx, dy)`.
pub fn company_line(seed: u32, dx: i32, dy: i32) -> Sim {
    let mut sim = Sim::create(seed, CreateOptions::default());
    for m in MODELS {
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
/// stand on an open map, for tests and the 2D game.
pub fn on_campus(seed: u32, actions: Vec<Action>) -> Sim {
    let mut sim = Sim::create(seed, CreateOptions { campus: true, ..CreateOptions::default() });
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
            ActionKind::Place { x, y, .. } | ActionKind::Remove { x, y, .. } | ActionKind::SetFilter { x, y, .. } => {
                *x += dx;
                *y += dy;
            }
            other => panic!("a layout is built with place, remove and filter actions, not {other:?}"),
        }
        a
    };
    actions.into_iter().map(shift).collect()
}

/// A merger, a filter splitter and a splitter at work: coal, user stories and juniors share one belt, the
/// coal is picked off it, and the rest is dealt out.
pub fn junction_line_actions() -> Vec<Action> {
    use MachineType as M;
    let mut a = vec![
        place(M::CoalMine, at(1, 3), E),
        place(M::ProductOwner, at(1, 6), E),
        place(M::University, at(1, 9), E),
        place(M::Merger, at(7, 7), E),
        place(M::FilterSplitter, at(10, 7), E),
        Action::new(ActionKind::SetFilter {
            x: 10,
            y: 7,
            item: Some(ItemKind::Coal),
        }),
        place(M::Splitter, at(10, 4), N),
    ];
    for x in 3..7 {
        a.extend(belts(&[(x, 4, E), (x, 7, E), (x, 9, E)]));
    }
    a.extend(belts(&[(7, 4, S), (7, 5, S), (7, 6, S), (7, 9, N), (7, 8, N)]));
    a.extend(belts(&[(8, 7, E), (9, 7, E), (11, 7, E)]));
    a.extend(belts(&[(10, 6, N), (10, 5, N), (10, 8, S), (10, 9, S)]));
    a.extend(belts(&[(9, 4, W), (10, 3, N), (11, 4, E)]));
    for (x, y) in [(12, 7), (10, 10), (8, 4), (10, 2), (12, 4)] {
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
