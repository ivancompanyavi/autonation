//! Laying belts and lines: pick where a run starts and where it ends, and it finds its own way in
//! between, around what stands there. Ends snap to what is aimed at: a building's nearest free
//! port, a belt to continue or to join, or a plain cell. Which ports and belts connect, and what
//! it costs, comes from the sim; this only plans the route.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

use autonation_sim::config::{ConnectionType, PortKind, tiers_of};
use autonation_sim::entities::entity_name;
use autonation_sim::grid::{DX, DY, opposite};
use autonation_sim::inspect::run_view;
use autonation_sim::layout::Layout;
use autonation_sim::moves::feed_cells;
use autonation_sim::ports::{Port, ports_of};
use autonation_sim::world::World;
use autonation_sim::{Dir, Entity, EntityType, Layer, MachineEntity};
use glam::Vec2;

use crate::place::{cell_size, corner};

pub type Cell = (i32, i32);

/// What the crosshair pointed at when the player chose an end of the run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aim {
    pub cell: Cell,
    /// the exact spot, in metres on the floor plan: it picks the nearest port
    pub at: Vec2,
}

/// A run of belts or lines as it would be laid now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    /// every new piece, from start to end, and the way it faces
    pub pieces: Vec<(Cell, Dir)>,
    /// the belt it continues, and the quarter turns that belt makes to feed it
    pub turned: Option<(Cell, u8)>,
    /// the building or belt it comes from, and the one it leads into
    pub from: Option<&'static str>,
    pub into: Option<&'static str>,
    /// $ for all of it (None in a sandbox)
    pub price: Option<f64>,
    /// why it can't be laid, if it can't
    pub problem: Option<String>,
}

/// Where a run can start.
struct Start {
    cell: Cell,
    /// the way things come in: out of a port, or along the belt it continues
    heading: Option<Dir>,
    /// `cell` holds a belt already, which the run continues
    continues: bool,
    /// the entity it comes from
    source: Option<u32>,
}

/// Cells a run may end on, each with the way its last piece must face, if that matters.
struct End {
    goals: Vec<(Cell, Option<Dir>)>,
    into: Option<u32>,
}

/// Costs of a route: the shortest one, then the one with the fewest turns. Setting off along the
/// other axis than `prefer` costs more than a turn, so R picks which leg of a corner comes first.
const STEP: u32 = 100;
const TURN: u32 = 10;
const OTHER_AXIS: u32 = 15;

fn step((x, y): Cell, d: Dir) -> Cell {
    (x + DX[d as usize], y + DY[d as usize])
}

struct Planner<'a> {
    w: &'a World,
    layout: &'a Layout,
    ty: EntityType,
}

/// Plan the run of `ty` from `from` to `to`; without `to`, its first piece only. `dir` is the way
/// the tool faces.
pub fn plan(w: &mut World, ty: EntityType, tier: usize, from: Aim, to: Option<Aim>, dir: Dir) -> Run {
    let layout = w.layout();
    let p = Planner { w, layout: &layout, ty };
    let mut run = p.run(from, to, dir).unwrap_or_else(|(cells, problem)| Run {
        pieces: cells.into_iter().map(|c| (c, dir)).collect(),
        problem: Some(problem),
        ..Run::default()
    });
    let v = run_view(w, ty, run.pieces.len(), tier.min(ConnectionType::of(ty).map_or(0, |c| tiers_of(c).len() - 1)), run.pieces.first().map_or((0, 0), |p| p.0));
    run.price = v.price;
    if run.problem.is_none() && !v.problems.is_empty() {
        run.problem = Some(v.problems.join(". "));
    }
    run
}

/// The way out of the building or belt aimed at: what the tool faces as the run starts there.
pub fn heading(w: &mut World, ty: EntityType, from: Aim) -> Option<Dir> {
    let layout = w.layout();
    Planner { w, layout: &layout, ty }.start(from).ok()?.heading
}

/// The cells to show in red, and why.
type Refusal = (Vec<Cell>, String);

impl Planner<'_> {
    fn run(&self, from: Aim, to: Option<Aim>, dir: Dir) -> Result<Run, Refusal> {
        let start = self.start(from).map_err(|why| (vec![from.cell], why))?;
        let named = |id: Option<u32>| id.map(|id| entity_name(self.w.state.entities[&id].ty()));
        let mut run = Run { from: named(start.source), ..Run::default() };
        let Some(to) = to else {
            if !start.continues && !self.laid(start.cell) {
                run.pieces.push((start.cell, start.heading.unwrap_or(dir)));
            }
            return Ok(run);
        };
        let refuse = |why: String| (vec![start.cell, to.cell], why);
        let ends = self.ends(&start, from, to).map_err(refuse)?;
        let route = ends.iter().find_map(|end| self.route(&start, end, dir).map(|r| (r, end)));
        let (mut route, end) = route.ok_or_else(|| refuse("No free way through".into()))?;
        run.into = named(end.into);
        if start.continues {
            let (cell, faces) = route.remove(0);
            let turns = (faces + 4 - start.heading.unwrap_or(faces)) % 4;
            run.turned = (turns > 0).then_some((cell, turns));
        }
        // a cable runs on through the cells that already have one
        route.retain(|&(c, _)| start.continues && c == start.cell || !self.laid(c));
        if route.is_empty() && run.turned.is_none() {
            return Err(refuse("Already connected".into()));
        }
        run.pieces = route;
        Ok(run)
    }

    fn belt(&self) -> bool {
        self.ty == EntityType::Belt
    }

    fn entity(&self, c: Cell) -> Option<&Entity> {
        self.w.state.entities.get(&self.layout.at(Layer::Building, c.0, c.1))
    }

    fn machine(&self, c: Cell) -> Option<&MachineEntity> {
        self.entity(c).and_then(Entity::as_machine)
    }

    /// There is a piece of this very kind of line on the cell already.
    fn laid(&self, (x, y): Cell) -> bool {
        self.ty.is_line() && self.layout.at(Layer::of(self.ty), x, y) != 0
    }

    /// What keeps a new piece off this cell.
    fn obstacle(&self, c: Cell) -> Option<String> {
        if let Some(why) = self.layout.refusal(self.ty, c.0, c.1) {
            return Some(why.into());
        }
        let there = self.entity(c).filter(|_| self.belt())?;
        Some(format!("In the way: {}", entity_name(there.ty())))
    }

    /// The machine's ports `wanted` picks whose outside cell is free, nearest to the aim first.
    fn free_ports(&self, m: &MachineEntity, aim: Aim, wanted: impl Fn(PortKind) -> bool) -> (bool, Vec<Port>) {
        let all: Vec<Port> = ports_of(m.ty, m.x, m.y, m.dir).into_iter().filter(|p| wanted(p.kind)).collect();
        let mut free: Vec<Port> = all.iter().copied().filter(|p| self.obstacle((p.ox, p.oy)).is_none()).collect();
        let edge = |p: &Port| {
            let mid = (corner(p.x, p.y) + corner(p.ox, p.oy)) / 2.0;
            Vec2::new(mid.x, mid.z) + cell_size(p.x, p.y) / 2.0
        };
        free.sort_by(|a, b| edge(a).distance_squared(aim.at).total_cmp(&edge(b).distance_squared(aim.at)));
        (!all.is_empty(), free)
    }

    /// The ports a line of this kind plugs into.
    fn plugs(&self, kind: PortKind) -> bool {
        self.ty.line().is_some_and(|l| l.port() == kind)
    }

    fn start(&self, aim: Aim) -> Result<Start, String> {
        let plain = |cell| Start { cell, heading: None, continues: false, source: None };
        if let Some(m) = self.machine(aim.cell) {
            let name = entity_name(m.ty.into());
            let (any, ports) = self.free_ports(m, aim, |k| if self.belt() { k.gives_items() } else { self.plugs(k) });
            return match (ports.first(), any) {
                (Some(p), _) => Ok(Start { heading: self.belt().then_some(p.side), source: Some(m.id), ..plain((p.ox, p.oy)) }),
                (None, true) => Err(format!("No free output on the {name}")),
                // a cable can pass under a building that has no use for it
                (None, false) if !self.belt() => Ok(plain(aim.cell)),
                (None, false) => Err(format!("Nothing leaves the {name} by belt")),
            };
        }
        if let Some(Entity::Belt(b)) = self.entity(aim.cell).filter(|_| self.belt()) {
            let ahead = step(aim.cell, b.dir);
            if self.takes_from(ahead, b.dir) {
                return Err("That belt already leads somewhere. Use a splitter to branch off it".into());
            }
            return Ok(Start { heading: Some(b.dir), continues: true, source: Some(b.id), ..plain(aim.cell) });
        }
        match self.obstacle(aim.cell) {
            Some(why) => Err(why),
            None => Ok(plain(aim.cell)),
        }
    }

    /// Something on `cell` takes items from a belt that faces it going `dir`.
    fn takes_from(&self, cell: Cell, dir: Dir) -> bool {
        match self.entity(cell) {
            Some(Entity::Belt(b)) => b.dir != opposite(dir),
            Some(Entity::Machine(m)) => {
                ports_of(m.ty, m.x, m.y, m.dir).iter().any(|p| p.kind == PortKind::In && (p.x, p.y) == cell && p.side == opposite(dir))
            }
            _ => false,
        }
    }

    /// Where the run may end for this aim, best first.
    fn ends(&self, start: &Start, from: Aim, to: Aim) -> Result<Vec<End>, String> {
        if let Some(m) = self.machine(to.cell) {
            let name = entity_name(m.ty.into());
            let (any, mut ports) = self.free_ports(m, to, |k| if self.belt() { k == PortKind::In } else { self.plugs(k) });
            // from one building to itself: not through the port it started at
            ports.retain(|p| self.belt() || start.source != Some(m.id) || (p.ox, p.oy) != start.cell);
            // the belt that is being continued may already stand at the port
            if start.continues {
                let here = |p: &Port| p.kind == PortKind::In && (p.ox, p.oy) == start.cell;
                ports.splice(0..0, ports_of(m.ty, m.x, m.y, m.dir).into_iter().filter(here));
            }
            if !ports.is_empty() {
                let end = |p: &Port| End { goals: vec![((p.ox, p.oy), self.belt().then_some(opposite(p.side)))], into: Some(m.id) };
                return Ok(ports.iter().map(end).collect());
            }
            if any {
                return Err(format!("No free input on the {name}"));
            }
            if self.belt() {
                return Err(format!("The {name} takes nothing by belt"));
            }
        }
        if let Some(Entity::Belt(b)) = self.entity(to.cell).filter(|_| self.belt()) {
            if start.continues && start.cell == to.cell {
                return Err("Now point at where it should lead".into());
            }
            let width = self.layout.width;
            let goals: Vec<(Cell, Option<Dir>)> = feed_cells(self.w, b.id)
                .into_iter()
                .map(|(c, d)| ((c as i32 % width, c as i32 / width), Some(d)))
                .filter(|&(c, _)| c == start.cell || self.obstacle(c).is_none())
                .collect();
            if goals.is_empty() {
                return Err("No room to join that belt".into());
            }
            return Ok(vec![End { goals, into: Some(b.id) }]);
        }
        if let Some(why) = self.obstacle(to.cell) {
            return Err(why);
        }
        // Next to an input port the last belt turns into it. Clicking one cell twice lays one belt
        // the way the tool faces.
        let single = from.cell == to.cell;
        let fed = if single || !self.belt() { None } else { self.input_beside(to.cell, start.source) };
        Ok(vec![End { goals: vec![(to.cell, fed.map(|(_, d)| d))], into: fed.map(|(id, _)| id) }])
    }

    /// A machine whose input port opens onto this cell, and the way a belt there must face.
    fn input_beside(&self, c: Cell, source: Option<u32>) -> Option<(u32, Dir)> {
        (0..4u8).find_map(|d| {
            let m = self.machine(step(c, d)).filter(|m| Some(m.id) != source)?;
            self.takes_from(step(c, d), d).then_some((m.id, d))
        })
    }

    /// Cells that would pick up items from something else: in front of other belts, and outside
    /// the outputs of machines the run doesn't come from.
    fn fed_by_others(&self, start: &Start) -> HashSet<Cell> {
        let mut fed = HashSet::new();
        if !self.belt() {
            return fed;
        }
        for id in &self.layout.belts {
            let b = self.w.state.belt(*id).unwrap();
            fed.insert(step((b.x, b.y), b.dir));
        }
        for id in self.layout.machines.iter().filter(|id| start.source != Some(**id)) {
            fed.extend(self.layout.ports(*id).iter().filter(|p| p.kind.gives_items()).map(|p| (p.ox, p.oy)));
        }
        fed
    }

    /// The cheapest way from the start to one of the end's goals: every cell with the way its
    /// piece faces.
    fn route(&self, start: &Start, end: &End, prefer: Dir) -> Option<Vec<(Cell, Dir)>> {
        let fed = self.fed_by_others(start);
        let goal = |c: Cell| end.goals.iter().find(|(g, _)| *g == c);
        let passable = |c: Cell| self.obstacle(c).is_none() && (!fed.contains(&c) || goal(c).is_some());
        let left = |c: Cell| end.goals.iter().map(|((x, y), _)| x.abs_diff(c.0) + y.abs_diff(c.1)).min().unwrap_or(0) * STEP;

        // A state is a cell and the way the run came into it (4: it starts here).
        type Node = (Cell, u8);
        const HERE: u8 = 4;
        let first: Node = (start.cell, HERE);
        let mut cost: HashMap<Node, u32> = HashMap::from([(first, 0)]);
        let mut back: HashMap<Node, Node> = HashMap::new();
        let mut open = BinaryHeap::from([Reverse((left(start.cell), 0u32, first, false))]);
        while let Some(Reverse((_, so_far, node, done))) = open.pop() {
            let (cell, came) = node;
            // `done` nodes went through the queue with their last turn paid for
            if done {
                let last = goal(cell).and_then(|(_, d)| *d);
                let faces = last.unwrap_or(if came == HERE { start.heading.filter(|&h| prefer == opposite(h)).unwrap_or(prefer) } else { came });
                let mut route = vec![(cell, faces)];
                let mut at = node;
                while let Some(&before) = back.get(&at) {
                    route.push((before.0, at.1));
                    at = before;
                }
                route.reverse();
                return Some(route);
            }
            if so_far > cost[&node] {
                continue;
            }
            let heading = if came == HERE { start.heading } else { Some(came) };
            if let Some((_, last)) = goal(cell) {
                let reversed = matches!((last, heading), (Some(l), Some(h)) if *l == opposite(h));
                if !reversed {
                    let turn = matches!((last, heading), (Some(l), Some(h)) if *l != h) as u32 * TURN;
                    open.push(Reverse((so_far + turn, so_far + turn, node, true)));
                }
            }
            for d in 0..4u8 {
                let next = step(cell, d);
                if heading == Some(opposite(d)) || !passable(next) {
                    continue;
                }
                let turn = heading.is_some_and(|h| h != d) as u32 * TURN;
                let axis = (came == HERE && d % 2 != prefer % 2) as u32 * OTHER_AXIS;
                let total = so_far + STEP + turn + axis;
                let to: Node = (next, d);
                if cost.get(&to).is_none_or(|&c| total < c) {
                    cost.insert(to, total);
                    back.insert(to, node);
                    open.push(Reverse((total + left(next), total, to, false)));
                }
            }
        }
        None
    }
}
