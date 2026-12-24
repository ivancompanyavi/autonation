//! The test map: a public company with everything open, and a stand for every building and every recipe, at work.
//! It is worked out from the tables (PLACEABLE, BUILDINGS, MODELS, the tiers), so what is added to them turns up here
//! by itself. A stand is the building, a belt for each thing it takes, on which that thing turns up out of nowhere
//! (`samples.rs`), and a trash behind each way out. `tests/test_map.rs` fails when something has no stand, or stands
//! still in it: the map is full, or it needs something that a stand doesn't give it yet.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::areas::area;
use crate::config::{
    AgentRole, BuildingDef, ConnectionType, GEAR, InputSlot, Level, MILESTONES, MODELS, NAMED_CLIENTS, PortKind, RESEARCH, SUBJECTS, Treatment, UPGRADES, Unit, UpgradeEffect, building, model_order,
    tiers_of,
};
use crate::entities::{LINE_TYPES, PLACEABLE, compute_demand, has_filter, needs_compute, needs_power, power_demand, slots_of, work};
use crate::grid::{DX, DY, opposite};
use crate::ports::ports_of;
use crate::scenarios::{ALL_THE_MACHINES, At, E, room_actions};
use crate::sim::{CreateOptions, Sim};
use crate::types::{Action, ActionKind, ClientOrder, Dir, EntityType, ItemKind, LineType, MachineEntity, MachineType, Sample, SampleBelt};

/// The newest model that is trained: by then every quirk has turned up. The next one is training.
pub const NEWEST: &str = "6.0";
/// In the bank, so that nothing is too dear to try.
const CASH: f64 = 1e12;
const POINTS: f64 = 10_000.0;
const STOCK_OPTIONS: u32 = 50;
/// Every so many of what a building may refuse is one that it does refuse.
const ONE_IN: usize = 4;

/// The areas whose lines are one network, and the one of them where its power and compute are made.
struct Grid {
    plant: &'static str,
    areas: &'static [&'static str],
}
/// Agents have the yard to themselves: with everything else on it, one network would be short of what lines carry.
const AGENTS: Grid = Grid { plant: "campus-yard", areas: &["campus-yard"] };
const COMPANY: Grid = Grid { plant: "data-center", areas: &["data-center", "annex", "second-floor", "office-hall"] };
/// Where people work with neither power nor compute, there are no lines to lay.
const PEOPLE: &[&str] = &["garage", "office-hall", "second-floor", "annex"];

/// A machine as it stands somewhere.
#[derive(Clone)]
struct Piece {
    ty: MachineType,
    recipe: Option<&'static str>,
    model: Option<&'static str>,
    tier: Option<usize>,
    /// its posts are filled
    staffed: bool,
    at: (i32, i32),
}

/// A machine with its belts and trashes, in cells counted from its own corner.
#[derive(Clone, Default)]
struct Stand {
    machines: Vec<Piece>,
    belts: Vec<(i32, i32, Dir, usize)>,
    lines: Vec<(LineType, i32, i32, usize)>,
    samples: Vec<SampleBelt>,
    /// what else has to stay free: where lines plug in
    keep: Vec<(i32, i32)>,
}

impl Piece {
    fn new(ty: MachineType) -> Piece {
        Piece { ty, recipe: None, model: building(ty).agent.map(|_| MODELS[0].id), tier: None, staffed: true, at: (0, 0) }
    }

    fn entity(&self) -> MachineEntity {
        let mut m = MachineEntity::stand_in(self.ty, self.model.map(Into::into));
        m.recipe = self.recipe.map(Into::into);
        m
    }

    fn cells(&self) -> impl Iterator<Item = (i32, i32)> + use<> {
        let ((x, y), size) = (self.at, building(self.ty).size);
        (0..size * size).map(move |i| (x + i % size, y + i / size))
    }
}

/// What turns up on the belt into `slot`: everything it takes, as the buildings before it would have made it.
fn samples_for(def: &BuildingDef, ty: MachineType, slot: &InputSlot) -> Vec<Sample> {
    let picky = matches!(ty, MachineType::DemoRoom | MachineType::WhiteboardRoom);
    // whoever checks code gets code to check, and what makes up for a quirk gets the quirk
    let quirk = |ok: fn(&crate::config::ModelDef) -> bool| MODELS.iter().find(|m| ok(m)).map(|m| m.id);
    let writer = match def.treats {
        Some(Treatment::Finish) => quirk(|m| m.todo_rate > 0.0),
        Some(Treatment::Simplify) => quirk(|m| m.blocks_inside > 0.0),
        _ => (def.tests_code.is_some() || def.output == Some(ItemKind::Code)).then_some("2.0"),
    };
    let kinds = std::iter::once(slot.kind).chain(slot.also_accepts.iter().copied());
    let one = |kind| Sample {
        kind,
        model: writer.filter(|_| kind == ItemKind::Code).map(Into::into),
        validated: match kind {
            ItemKind::Code => writer.is_none(),
            ItemKind::Feature => ty != MachineType::DemoRoom,
            _ => false,
        },
        misread: false,
    };
    let mut out: Vec<Sample> = kinds.map(one).collect();
    if picky {
        out = (0..ONE_IN).map(|i| Sample { misread: i == ONE_IN - 1, ..out[i % out.len()].clone() }).collect();
    }
    out
}

/// The stand of one machine.
fn stand(piece: Piece) -> Stand {
    let ty = piece.ty;
    let m = piece.entity();
    let def = work(&m);
    let mut s = Stand { machines: vec![piece], ..Stand::default() };
    let ports = ports_of(ty, 0, 0, E);
    let ways_in = ports.iter().filter(|p| p.kind == PortKind::In);
    let mut arriving: Vec<Vec<Sample>> = slots_of(def).into_iter().map(|slot| samples_for(def, ty, slot)).collect();
    if def.supplies.is_some() {
        // a big one burns more than one belt brings
        arriving = arriving.iter().cycle().take(arriving.len() * ways_in.clone().count()).cloned().collect();
    }
    let plain = |kind| Sample { kind, model: None, validated: false, misread: false };
    if arriving.is_empty() {
        // it takes anything
        let one_each = [ItemKind::Data, ItemKind::Docs, ItemKind::Coal];
        arriving = ways_in.clone().enumerate().map(|(i, _)| if ways_in.clone().count() == 1 { vec![plain(one_each[0]), plain(one_each[1])] } else { vec![plain(one_each[i % 3])] }).collect();
    }
    for (port, gives) in ways_in.zip(arriving) {
        let (dx, dy) = (DX[port.side as usize], DY[port.side as usize]);
        for i in 0..2 {
            s.belts.push((port.ox + dx * i, port.oy + dy * i, opposite(port.side), 0));
        }
        s.samples.push(SampleBelt { x: port.ox + dx, y: port.oy + dy, gives, given: 0 });
    }
    // one way out of each kind, but every way out of what deals things out
    let mut seen = vec![];
    for port in ports.iter().filter(|p| p.kind.gives_items()) {
        if seen.contains(&port.kind) && !def.routes {
            continue;
        }
        let bugs = def.writes_code.is_some_and(|c| c.bugs > 0.0) || def.answers.is_some_and(|a| a.bugs > 0);
        if port.kind == PortKind::Bug && !bugs || port.kind == PortKind::Out && def.output.is_none() && !def.routes {
            continue;
        }
        seen.push(port.kind);
        s.end(port.ox, port.oy, port.side);
    }
    s.keep = ports.iter().filter(|p| matches!(p.kind, PortKind::Power | PortKind::Compute)).map(|p| (p.ox, p.oy)).collect();
    s
}

impl Stand {
    /// A belt out at (x, y), and a trash.
    fn end(&mut self, x: i32, y: i32, dir: Dir) {
        self.belts.push((x, y, dir, 0));
        let at = (x + DX[dir as usize], y + DY[dir as usize]);
        self.machines.push(Piece { at, ..Piece::new(MachineType::Trash) });
    }

    fn cells(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        let belts = self.belts.iter().map(|b| (b.0, b.1));
        let lines = self.lines.iter().map(|l| (l.1, l.2));
        self.machines.iter().flat_map(Piece::cells).chain(belts).chain(lines).chain(self.keep.iter().copied())
    }

    fn moved(mut self, dx: i32, dy: i32) -> Stand {
        self.machines.iter_mut().for_each(|m| m.at = (m.at.0 + dx, m.at.1 + dy));
        self.belts.iter_mut().for_each(|b| (b.0, b.1) = (b.0 + dx, b.1 + dy));
        self.lines.iter_mut().for_each(|l| (l.1, l.2) = (l.1 + dx, l.2 + dy));
        self.samples.iter_mut().for_each(|s| (s.x, s.y) = (s.x + dx, s.y + dy));
        self.keep.iter_mut().for_each(|c| *c = (c.0 + dx, c.1 + dy));
        self
    }
}

/// Every tier of belts and lines, side by side. These lines lead nowhere.
fn tiers() -> [Stand; 2] {
    let (mut belts, mut lines) = (Stand::default(), Stand::default());
    for tier in 0..tiers_of(ConnectionType::Belt).len() {
        let y = tier as i32;
        belts.belts.extend((0..5).map(|x| (x, y, E, tier)));
        belts.samples.push(SampleBelt { x: 0, y, gives: samples_for(building(MachineType::ShipIt), MachineType::ShipIt, building(MachineType::ShipIt).input.as_ref().unwrap()), given: 0 });
        belts.machines.push(Piece { at: (5, y), ..Piece::new(MachineType::Trash) });
    }
    for (i, kind) in LINE_TYPES.into_iter().enumerate() {
        for tier in 0..tiers_of(ConnectionType::of(kind.into()).unwrap()).len() {
            lines.lines.extend((0..4).map(|x| (kind, x + 5 * i as i32, 2 * tier as i32, tier)));
        }
    }
    [belts, lines]
}

/// The stands of a building: one a recipe, or one a model for the agent whose habits differ.
fn stands_of(ty: MachineType) -> Vec<Stand> {
    let def = building(ty);
    let one = Piece::new(ty);
    if def.agent == Some(AgentRole::Coder) && def.team.is_none() {
        let models = MODELS.iter().take(model_order(NEWEST) as usize + 1);
        return models.enumerate().map(|(i, m)| stand(Piece { model: Some(m.id), staffed: i == 0, ..one.clone() })).collect();
    }
    if def.manages.is_some() {
        // it has nothing to do without an agent
        let mut s = stand(Piece::new(MachineType::Coder));
        let boss = stand(one).moved(0, -1 - def.size);
        s.machines.extend(boss.machines);
        s.keep.extend(boss.keep);
        return vec![s];
    }
    if def.recipes.is_empty() {
        return vec![stand(one)];
    }
    def.recipes.iter().map(|r| stand(Piece { recipe: Some(r.id), ..one.clone() })).collect()
}

/// Whether any of what a building does takes power or compute, and so has to stand near lines.
fn on_lines(def: &BuildingDef) -> bool {
    needs_power(def) || needs_compute(def) || def.supplies.is_some() || def.manages.is_some() || def.recipes.iter().any(|r| needs_power(&r.work) || needs_compute(&r.work))
}

/// Links stand where their two ends face each other, so their places are given: rows and columns of the areas.
/// The belts of a link have a stand for each tier; what a thin riser or trunk line lets through would be the limit
/// of the whole network, so those have only their best one.
fn links() -> Vec<Stand> {
    use MachineType as M;
    let cell = |id: &str, x: i32, y: i32| area(id).map(|a| (a.x + x, a.row() + y)).expect("an area of the campus");
    let mut out = vec![];
    for tier in 0..3 {
        let row = 2 * tier as i32;
        for (ty, from, to) in [(M::BeltLift, cell("office-hall", 4, 14 + row), cell("second-floor", 4, 14 + row)), (M::BeltBridge, cell("second-floor", 31, 1 + row), cell("annex", 0, 1 + row))] {
            let mut s = stand(Piece { tier: Some(tier), ..Piece::new(ty) }).moved(from.0, from.1);
            for b in &mut s.belts {
                b.3 = tier;
            }
            out.push(s);
            let mut exit = Stand::default();
            exit.keep.push(to);
            exit.end(to.0 + 1, to.1, E);
            out.push(exit);
        }
    }
    let best = Some(2);
    for (ty, from, to) in [
        (M::PowerTrunk, cell("office-hall", 10, 19), cell("data-center", 10, 0)),
        (M::ComputeTrunk, cell("office-hall", 12, 19), cell("data-center", 12, 0)),
        (M::PowerRiser, cell("office-hall", 10, 16), cell("second-floor", 10, 16)),
        (M::ComputeRiser, cell("office-hall", 12, 16), cell("second-floor", 12, 16)),
        (M::PowerTrunk, cell("second-floor", 31, 13), cell("annex", 0, 13)),
        (M::ComputeTrunk, cell("second-floor", 31, 15), cell("annex", 0, 15)),
    ] {
        out.push(Stand { machines: vec![Piece { tier: best, at: from, ..Piece::new(ty) }], keep: vec![to], ..Stand::default() });
    }
    out
}

/// The floor plan while it is being drawn.
#[derive(Default)]
struct Plan {
    placed: Vec<Stand>,
    /// cells of stands, and a cell around each to walk in
    taken: HashSet<(i32, i32)>,
}

impl Plan {
    fn put(&mut self, s: Stand) {
        let cells: Vec<_> = s.cells().collect();
        self.taken.extend(cells.iter().flat_map(|&(x, y)| (0..9).map(move |i| (x + i % 3 - 1, y + i / 3 - 1))));
        self.placed.push(s);
    }

    /// The first free place in these areas, row by row. A stand that fits nowhere is left out, and missed by the test.
    fn find_place(&mut self, s: Stand, areas: &[&str]) {
        let cells: Vec<_> = s.cells().collect();
        let least = |f: fn(&(i32, i32)) -> i32| cells.iter().map(f).min().unwrap_or(0);
        let (left, top) = (least(|c| c.0), least(|c| c.1));
        for a in areas.iter().filter_map(|id| area(id)) {
            for i in 0..a.width * a.height {
                let (dx, dy) = (a.x + i % a.width - left, a.row() + i / a.width - top);
                if cells.iter().all(|&(x, y)| a.contains(x + dx, y + dy) && !self.taken.contains(&(x + dx, y + dy))) {
                    return self.put(s.moved(dx, dy));
                }
            }
        }
    }

    /// Lines of one kind that join every port of that kind in an area, round the machines.
    fn wire(&self, kind: LineType, id: &str) -> Vec<(i32, i32)> {
        let a = area(id).expect("an area of the campus");
        let port = if kind == LineType::PowerLine { PortKind::Power } else { PortKind::Compute };
        let mut machines: Vec<(MachineType, (i32, i32))> = self.placed.iter().flat_map(|s| &s.machines).map(|m| (m.ty, m.at)).collect();
        // the far ends of links
        for (ty, at) in machines.clone() {
            if let Some(there) = building(ty).link.and_then(|l| crate::links::partner(ty, at.0, at.1).ok().map(|p| (l.other, (p.x, p.y)))) {
                machines.push(there);
            }
        }
        let mut blocked: HashSet<(i32, i32)> = machines.iter().flat_map(|&(ty, at)| Piece { at, ..Piece::new(ty) }.cells()).collect();
        let loose = self.placed.iter().flat_map(|s| &s.lines).flat_map(|l| [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)].map(|d| (l.1 + d.0, l.2 + d.1)));
        blocked.extend(loose);
        let free = |c: (i32, i32)| a.contains(c.0, c.1) && !blocked.contains(&c);
        let mut ends = machines.iter().filter(|m| a.contains(m.1.0, m.1.1)).filter_map(|&(ty, (x, y))| {
            // links have a port on every side: one is enough
            ports_of(ty, x, y, E).into_iter().filter(|p| p.kind == port).map(|p| (p.ox, p.oy)).find(|&c| free(c))
        });
        let Some(first) = ends.next() else { return vec![] };
        let (mut net, mut known) = (vec![first], HashSet::from([first]));
        for end in ends {
            // the shortest way from here to what is laid already
            let (mut from, mut queue) = (HashMap::from([(end, end)]), VecDeque::from([end]));
            while let Some(at) = queue.pop_front() {
                if known.contains(&at) {
                    let mut c = at;
                    while from[&c] != c {
                        c = from[&c];
                        if known.insert(c) {
                            net.push(c);
                        }
                    }
                    break;
                }
                for d in 0..4 {
                    let next = (at.0 + DX[d], at.1 + DY[d]);
                    if free(next) && !from.contains_key(&next) {
                        from.insert(next, at);
                        queue.push_back(next);
                    }
                }
            }
        }
        net
    }
}

/// What makes the power and compute that these machines and a training run draw together.
fn plant(grid: &Grid, stands: &[Stand], training: f64) -> Vec<Stand> {
    use MachineType as M;
    let machines = || stands.iter().flat_map(|s| &s.machines).map(Piece::entity);
    let compute: f64 = training + machines().map(|m| compute_demand(&m, None)).sum::<f64>();
    let gives = |ty: M| building(ty).supplies.map_or(1.0, |s| s.amount);
    let halls = (compute / (gives(M::GpuHall) * area(grid.plant).map_or(1.0, |a| a.compute_factor))).ceil();
    let power: f64 = machines().map(|m| power_demand(&m, None)).sum::<f64>() + halls * building(M::GpuHall).power;
    // one more than it takes, for what the player adds
    let turbines = (power / gives(M::TurbineHall)).ceil() + 1.0;
    let some = |ty, n: f64| (0..n as usize).map(move |_| stand(Piece::new(ty)));
    some(M::TurbineHall, turbines).chain(some(M::GpuHall, halls)).collect()
}

fn plan() -> Plan {
    let mut plan = Plan::default();
    // the gates stay clear
    plan.taken.extend((3..7).flat_map(|y| [(19, y), (23, y)]));
    plan.taken.extend((38..42).flat_map(|x| [(x, 19), (x, 23)]));
    links().into_iter().for_each(|s| plan.put(s));
    let (mut agents, mut company, mut people) = (vec![], vec![], tiers().to_vec());
    for ty in PLACEABLE.iter().filter_map(|t| t.machine()).filter(|&t| building(t).link.is_none()) {
        let def = building(ty);
        let to = if def.agent.is_some() || def.manages.is_some() {
            &mut agents
        } else if on_lines(def) {
            &mut company
        } else {
            &mut people
        };
        to.extend(stands_of(ty));
    }
    let next = RESEARCH.iter().find(|r| r.after == Some(NEWEST)).map_or(0.0, |r| r.compute_demand);
    for (grid, stands, training) in [(AGENTS, agents, 0.0), (COMPANY, company, next)] {
        let (made, used): (Vec<_>, Vec<_>) = stands.into_iter().partition(|s| building(s.machines[0].ty).supplies.is_some());
        for s in plant(&grid, &used, training).into_iter().chain(made) {
            plan.find_place(s, &[grid.plant]);
        }
        let rest: Vec<&str> = if grid.areas.len() > 1 { grid.areas[1..].to_vec() } else { grid.areas.to_vec() };
        used.into_iter().for_each(|s| plan.find_place(s, &rest));
    }
    people.into_iter().for_each(|s| plan.find_place(s, PEOPLE));
    plan
}

/// Everything that stands on the campus, and what turns up on its belts.
pub fn test_map_actions() -> (Vec<Action>, Vec<SampleBelt>) {
    let plan = plan();
    let put = |ty: EntityType, (x, y): (i32, i32), dir: Option<Dir>, model: Option<&str>, tier: Option<usize>| {
        Action::new(ActionKind::Place { ty, x, y, dir, model: model.map(Into::into), tier: tier.map(|t| t as i64) })
    };
    let mut a = vec![];
    let mut levels = Level::ALL.into_iter().cycle();
    for s in &plan.placed {
        for m in &s.machines {
            let (x, y) = m.at;
            a.push(put(m.ty.into(), m.at, Some(E), m.model, m.tier));
            if let Some(recipe) = m.recipe.filter(|r| building(m.ty).recipes[0].id != *r) {
                a.push(Action::new(ActionKind::SetRecipe { x, y, recipe: recipe.into() }));
            }
            if has_filter(m.ty) {
                a.push(Action::new(ActionKind::SetFilter { x, y, item: Some(ItemKind::Docs) }));
            }
            for _ in 0..building(m.ty).posts.filter(|_| m.staffed).map_or(0, |p| p.count) {
                let from = building(m.ty).posts.map_or(Level::Junior, |p| p.from);
                let level = levels.find(|l| *l >= from).expect("they come round again");
                a.push(Action::new(ActionKind::Hire { x, y, level }));
            }
        }
        a.extend(s.belts.iter().map(|&(x, y, dir, tier)| put(EntityType::Belt, (x, y), Some(dir), None, Some(tier))));
        a.extend(s.lines.iter().map(|&(kind, x, y, tier)| put(kind.into(), (x, y), None, None, Some(tier))));
    }
    for kind in LINE_TYPES {
        let best = tiers_of(ConnectionType::of(kind.into()).unwrap()).len() - 1;
        for id in AGENTS.areas.iter().chain(COMPANY.areas) {
            a.extend(plan.wire(kind, id).into_iter().map(|c| put(kind.into(), c, None, None, Some(best))));
        }
    }
    (a, plan.placed.into_iter().flat_map(|s| s.samples).collect())
}

/// A public company that owns the campus, with whatever has to be opened, bought or learned open, and nothing built.
fn open_company(seed: u32) -> Sim {
    let mut sim = Sim::create(seed, CreateOptions { tutorial: false, campaign: true, campus: true });
    let st = sim.state_mut();
    st.milestones_reached = MILESTONES.iter().map(|m| m.index).collect();
    st.unlocked_models = MODELS.iter().take(model_order(NEWEST) as usize + 1).map(|m| m.id.to_string()).collect();
    st.completed_research = RESEARCH.iter().filter(|r| st.model_unlocked(r.unlocks_model)).map(|r| r.id.to_string()).collect();
    // what makes something faster or cheaper is left for sale
    let opens = |id: &str| {
        let all = PLACEABLE.iter().filter_map(|t| t.machine()).map(building);
        all.flat_map(|d| std::iter::once(d.requires_upgrade).chain(d.recipes.iter().map(|r| r.work.requires_upgrade))).any(|u| u == Some(id))
    };
    let needed = UPGRADES.iter().filter(|u| matches!(u.effect, UpgradeEffect::Area { .. } | UpgradeEffect::Tier { .. }) || opens(u.id));
    st.upgrades = needed.map(|u| u.id.to_string()).collect();
    st.findings = SUBJECTS.iter().map(|s| s.about).collect();
    st.points = POINTS;
    st.stock.earned = STOCK_OPTIONS;
    st.stock.gear = GEAR.iter().map(|g| g.id.to_string()).collect();
    // one client served, one with something to teach, the others with an order to give. What they teach is known
    let order = |client: &str, done, learned: Option<&str>| ClientOrder { client: client.into(), since: 0, seen: 0, done, learned: learned.map(Into::into) };
    st.orders = vec![order(NAMED_CLIENTS[0].id, true, Some(NAMED_CLIENTS[0].recipes[0].1)), order(NAMED_CLIENTS[1].id, true, None)];
    st.orders.extend(NAMED_CLIENTS.iter().flat_map(|c| c.recipes).skip(1).map(|r| order("", true, Some(r.1))));
    st.company.cash = CASH;
    st.company.rounds_seen = st.milestones_reached.len();
    st.company.models_seen = st.unlocked_models.len();
    sim
}

/// The test map, just opened. What it is built with, and what it said about it, is for the tests.
pub fn test_map(seed: u32) -> Sim {
    test_map_with_warnings(seed).0
}

pub fn test_map_with_warnings(seed: u32) -> (Sim, Vec<String>) {
    let mut sim = open_company(seed);
    let (actions, samples) = test_map_actions();
    sim.state_mut().samples = samples;
    for a in actions {
        sim.queue(a);
    }
    // the shops that hire us have machines of their own: a line in the back room of each
    for (shop, line) in [("agency", &ALL_THE_MACHINES)] {
        sim.queue(ActionKind::TakeJob { job: shop.into() });
        for a in room_actions(shop, line, MODELS[0].id) {
            sim.queue(a);
        }
    }
    let mut events = sim.apply_pending();
    // the next model is in training, which is also when a labelling desk has something to do
    let gpu = |m: &&MachineEntity| building(m.ty).supplies.is_some_and(|s| s.unit == Unit::TokS) && area(COMPANY.plant).is_some_and(|a| a.contains(m.x, m.y));
    let at = sim.state().entities.values().filter_map(|e| e.as_machine()).find(gpu).map(|m| At { x: m.x, y: m.y });
    if let (Some(At { x, y }), Some(next)) = (at, RESEARCH.iter().find(|r| r.after == Some(NEWEST))) {
        sim.queue(ActionKind::StartTraining { research: next.id.into(), x, y });
        events.extend(sim.apply_pending());
    }
    let warnings = events.into_iter().filter(|e| e.level == crate::world::EventLevel::Warn).map(|e| e.text).collect();
    (sim, warnings)
}
