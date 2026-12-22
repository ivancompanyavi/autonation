//! Ready-made layouts for tests, the benchmark and the UIs: the design doc's "first hour" line, the
//! people-only Garage, a Series A line, the belt junctions, and a big factory for scale.

use serde::Serialize;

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

/// Where the Garage line's AI feature add-on stands.
pub const AI_LAB: At = at(16, 4);
const AI_SHIP_IT: At = at(20, 4);

/// What a player adds to the Garage line after the Seed round: an AI lab between the assembler and
/// Ship it, with a generator and a server of its own.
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
        place(M::CoalMine, at(10, 9), E),
        place(M::Generator, at(13, 9), E),
        place(M::Server, at(18, 8), E),
    ];
    a.extend(belts(&[(18, 4, E), (19, 4, E), (12, 9, E)]));
    a.extend(line(LineType::PowerLine, 15, 10, 18, 10));
    a.extend(line(LineType::PowerLine, 16, 6, 16, 9));
    a.extend(line(LineType::ComputeLine, 17, 10, 19, 10));
    a.extend(line(LineType::ComputeLine, 17, 6, 17, 9));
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
    // Seniors down into the senior reviewer's crew port (north).
    a.extend(belts(&[(14, 3, S), (14, 4, S), (14, 5, E), (15, 5, S)]));
    // Code east into the senior reviewer; rejects south to a trash; reviewed code to the assembler and Ship it.
    a.extend(belts(&[
        (7, 6, E),
        (8, 6, E),
        (9, 6, E),
        (10, 6, E),
        (11, 6, E),
        (12, 6, E),
        (13, 6, E),
        (14, 6, E),
    ]));
    a.push(place(M::SeniorDesk, l.senior_desk, E));
    a.extend(belts(&[(15, 7, S), (15, 8, S)]));
    a.push(place(M::Trash, l.trash, S));
    a.extend(belts(&[(16, 6, E)]));
    a.push(place(M::Assembler, l.assembler, E));
    a.extend(belts(&[(20, 6, E), (21, 6, E)]));
    a.push(place(M::ShipIt, l.ship_it, E));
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

/// A merger, a filter splitter and a splitter at work: coal, user stories and juniors share one belt, the
/// coal is picked off it, and the rest is dealt out.
pub fn junction_line(seed: u32) -> Sim {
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
