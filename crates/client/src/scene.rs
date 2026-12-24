//! What to draw: every entity with its model and place, items moving on belts, how each machine
//! is doing, and the ports of a building. Read from the sim; the adapter spawns meshes for it.

use std::collections::{HashMap, HashSet};
use std::f32::consts::FRAC_PI_2;

use autonation_sim::config::{BELT_TIERS, PortKind};
use autonation_sim::entities::size_of;
use autonation_sim::inspect::{LiveState, StatusState, belt_feeds, machine_status};
use autonation_sim::ports::ports_of;
use autonation_sim::{Dir, Entity, EntityType, ItemKind, LineType, MachineType, Sim};
use glam::Vec3;

use crate::game::Game;
use crate::gear::{self, Copier};
use crate::motion::belt_held;
use crate::models::{BeltShape, Look, Placed, belt_model, fittings, height, line_models, machine_model};
use crate::people::{Worker, crew};
use crate::place::{cell_size, corner, scale_at};
use crate::run::Run;

/// Which model an entity uses; a change of key means a new model.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ModelKey {
    Machine(MachineType),
    Belt(usize, BeltShape),
    /// kind, tier, and which neighbours (N, E, S, W) the cable runs to
    Line(LineType, usize, [bool; 4]),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Drawn {
    pub id: u32,
    pub key: ModelKey,
    /// centre of the footprint, on the ground
    pub pos: Vec3,
    pub yaw: f32,
    /// belts and lines are smaller in the back room of a shop; machines are made in their real size
    pub scale: f32,
    /// who is in it
    pub crew: Vec<Worker>,
}

/// Rotation (around +Y) that turns a model's front (-Z) to face `dir`.
pub fn yaw_of(dir: Dir) -> f32 {
    -(dir as f32) * FRAC_PI_2
}

/// Centre of a size×size footprint whose top-left cell is (x, y), on the ground.
pub fn footprint_centre(x: i32, y: i32, size: i32) -> Vec3 {
    corner(x, y) + Vec3::new(1.0, 0.0, 1.0) * (size as f32 / 2.0 * cell_size(x, y))
}

const DX: [i32; 4] = [0, 1, 0, -1];
const DY: [i32; 4] = [-1, 0, 1, 0];

/// Every entity to draw.
pub fn drawn(sim: &Sim) -> Vec<Drawn> {
    let st = sim.state();
    // Cells of each line kind, and the outside cells of power and compute ports, by direction
    // towards the building.
    let mut lines: HashSet<(LineType, i32, i32)> = HashSet::new();
    let mut plugs: HashMap<(LineType, i32, i32), Vec<usize>> = HashMap::new();
    for e in st.entities.values() {
        match e {
            Entity::Line(l) => {
                lines.insert((l.ty, l.x, l.y));
            }
            Entity::Machine(m) => {
                for p in ports_of(m.ty, m.x, m.y, m.dir) {
                    let kind = match p.kind {
                        PortKind::Power => LineType::PowerLine,
                        PortKind::Compute => LineType::ComputeLine,
                        _ => continue,
                    };
                    plugs.entry((kind, p.ox, p.oy)).or_default().push((p.side as usize + 2) % 4);
                }
            }
            Entity::Belt(_) => {}
        }
    }
    let feeds = belt_feeds(st, &[]);
    st.entities
        .values()
        .map(|e| match e {
            Entity::Machine(m) => Drawn {
                id: m.id,
                key: ModelKey::Machine(m.ty),
                pos: footprint_centre(m.x, m.y, size_of(e.ty())),
                yaw: yaw_of(m.dir),
                scale: 1.0,
                crew: crew(m),
            },
            Entity::Belt(b) => Drawn {
                id: b.id,
                key: ModelKey::Belt(b.tier, BeltShape::of(feeds[&(b.x, b.y)])),
                pos: footprint_centre(b.x, b.y, 1),
                yaw: yaw_of(b.dir),
                scale: scale_at(b.x, b.y),
                crew: vec![],
            },
            Entity::Line(l) => {
                let mut links = [false; 4];
                for d in 0..4 {
                    links[d] = lines.contains(&(l.ty, l.x + DX[d], l.y + DY[d]));
                }
                for &d in plugs.get(&(l.ty, l.x, l.y)).into_iter().flatten() {
                    links[d] = true;
                }
                Drawn { id: l.id, key: ModelKey::Line(l.ty, l.tier, links), pos: footprint_centre(l.x, l.y, 1), yaw: 0.0, scale: scale_at(l.x, l.y), crew: vec![] }
            }
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ItemDrawn {
    pub id: u32,
    pub kind: ItemKind,
    pub look: Look,
    /// on the belt's surface
    pub pos: Vec3,
    /// faces the way the belt runs
    pub yaw: f32,
    /// on its way across the belt, not waiting at its end
    pub moving: bool,
    /// as small as its belt
    pub scale: f32,
}

/// Height of a belt's surface, where items ride.
pub const ITEM_HEIGHT: f32 = 0.24;

/// A step in a direction on the map.
fn way(d: Dir) -> Vec3 {
    Vec3::new(DX[d as usize] as f32, 0.0, DY[d as usize] as f32)
}

/// Where something is that has gone `p` (0..1) of the way across a belt cell: to the right of its middle, ahead
/// of it (both in cells), and how far it is turned from the way the belt runs. `turned`: where belts meet, how
/// the one it came from runs against this one (1 comes from the left, 3 from the right).
fn ride(shape: BeltShape, turned: Option<Dir>, p: f32) -> (f32, f32, f32) {
    use BeltShape::*;
    // the bend is as wide as its model; where belts meet things turn late, on the belt they join
    let (side, r) = match (shape, turned) {
        (BendLeft, _) => (-1.0, 0.5),
        (BendRight, _) => (1.0, 0.5),
        (JoinLeft | JoinBoth, Some(1)) => (-1.0, 0.25),
        (JoinRight | JoinBoth, Some(3)) => (1.0, 0.25),
        _ => return (0.0, p - 0.5, 0.0),
    };
    let (lead, bend) = (0.5 - r, r * FRAC_PI_2);
    let gone = p * (2.0 * lead + bend);
    if gone < lead {
        (side * (0.5 - gone), 0.0, side * FRAC_PI_2)
    } else if gone < lead + bend {
        let a = (gone - lead) / r;
        (side * r * (1.0 - a.sin()), r * (1.0 - a.cos()), side * (FRAC_PI_2 - a))
    } else {
        (0.0, gone - lead - bend + r, 0.0)
    }
}

/// Items on belts and on the smart splitters that pick them, `alpha` of the way into the next tick.
pub fn items(sim: &Sim, alpha: f32) -> Vec<ItemDrawn> {
    let mut out = Vec::new();
    let feeds = belt_feeds(sim.state(), &[]);
    for e in sim.state().entities.values() {
        if let Entity::Machine(m) = e
            && let Some(kind) = m.filter
        {
            // what a smart splitter picks stands on its plinth
            let pos = footprint_centre(m.x, m.y, 1) + Vec3::Y * height(e.ty());
            out.push(ItemDrawn { id: m.id, kind, look: Look::Plain, pos, yaw: yaw_of(m.dir), moving: false, scale: 1.0 });
        }
        let Entity::Belt(b) = e else { continue };
        let Some(item) = &b.item else { continue };
        let tpc = BELT_TIERS[b.tier].ticks_per_cell.unwrap_or(10) as f32;
        let progress = b.progress as f32;
        let p = ((progress + if progress < tpc { alpha } else { 0.0 }) / tpc).min(1.0);
        let c = footprint_centre(b.x, b.y, 1);
        let (ahead, right) = (way(b.dir), way((b.dir + 1) % 4));
        let scale = scale_at(b.x, b.y);
        let (x, z, turn) = ride(BeltShape::of(feeds[&(b.x, b.y)]), b.last_in.map(|from| (from + 4 - b.dir) % 4), p);
        let pos = c + (right * x + ahead * z) * cell_size(b.x, b.y) + Vec3::Y * ITEM_HEIGHT * scale;
        out.push(ItemDrawn { id: item.id, kind: item.kind, look: Look::of(item), pos, yaw: yaw_of(b.dir) + turn, moving: !belt_held(e), scale });
    }
    out
}

/// How a machine is doing, for its face colour and the alert sign over it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mood {
    Working,
    Idle,
    /// stalled long enough to need the player
    Alert,
}

pub fn moods(sim: &mut Sim) -> Vec<(u32, Mood)> {
    let ids: Vec<u32> = sim.state().entities.values().filter_map(|e| e.as_machine().map(|m| m.id)).collect();
    let w = sim.world();
    ids.into_iter()
        .filter_map(|id| {
            let s = machine_status(w, id)?;
            let mood = match s.state {
                StatusState::Live(LiveState::Working) => Mood::Working,
                _ if s.alert => Mood::Alert,
                _ => Mood::Idle,
            };
            Some((id, mood))
        })
        .collect()
}

/// A port marker on the ground just outside a building.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PortMark {
    pub kind: PortKind,
    pub pos: Vec3,
    /// faces out of the building
    pub yaw: f32,
    pub scale: f32,
}

/// Markers on a small cell are small, but not so small that nobody sees them.
fn mark_scale(x: i32, y: i32) -> f32 {
    scale_at(x, y).max(0.35)
}

pub fn port_marks(sim: &Sim, id: u32) -> Vec<PortMark> {
    let Some(m) = sim.state().machine(id) else { return Vec::new() };
    ports_at(m.ty, m.x, m.y, m.dir)
}

/// The ports a building of type `ty` would have at (x, y) facing `dir` (for the build ghost).
pub fn ports_at(ty: MachineType, x: i32, y: i32, dir: Dir) -> Vec<PortMark> {
    ports_of(ty, x, y, dir)
        .into_iter()
        .map(|p| {
            let inner = footprint_centre(p.x, p.y, 1);
            let side = p.side as usize;
            let out = Vec3::new(DX[side] as f32, 0.0, DY[side] as f32);
            let half = cell_size(p.x, p.y) * 0.5;
            PortMark { kind: p.kind, pos: inner + out * (half + 0.05) + Vec3::Y * 0.05, yaw: yaw_of(p.side), scale: mark_scale(p.x, p.y) }
        })
        .collect()
}

/// Footprint (top-left cell and size) of an entity.
pub fn footprint(sim: &Sim, id: u32) -> Option<(i32, i32, i32)> {
    let e = sim.state().entities.get(&id)?;
    Some((e.x(), e.y(), size_of(e.ty())))
}

/// The building in hand, drawn see-through where it would go.
#[derive(Clone, PartialEq, Debug)]
pub struct Hologram {
    /// model files, placed relative to `centre` and `yaw`, and how big they are drawn
    pub files: Vec<Placed>,
    pub scale: f32,
    pub centre: Vec3,
    pub yaw: f32,
    /// it can be built here now
    pub ok: bool,
    /// the floor under it: centre of each cell, and whether that cell is free
    pub cells: Vec<(Vec3, bool)>,
    /// metres across each of them
    pub cell: f32,
    /// where belts and lines will connect
    pub ports: Vec<PortMark>,
}

pub fn hologram(g: &mut Game) -> Option<Hologram> {
    if !gear::at_work(g) {
        return None;
    }
    if g.target.copying.is_some() {
        return copy_hologram(g);
    }
    let (ty, (x, y)) = (g.hand?, g.target.anchor?);
    let tier = g.lay_tier(ty).unwrap_or(0);
    if let Some(run) = &g.target.run {
        return Some(run_hologram(g, ty, tier, run, (x, y)));
    }
    let whole = |file| vec![Placed { file, pos: Vec3::ZERO, yaw: 0.0 }];
    let centre = footprint_centre(x, y, size_of(ty));
    let (files, yaw, ports) = match ty {
        EntityType::Machine(m) => {
            let mut files = machine_model(m).map(|m| whole(m.file)).unwrap_or_default();
            files.extend(fittings(m, centre, yaw_of(g.dir)));
            (files, yaw_of(g.dir), ports_at(m, x, y, g.dir))
        }
        EntityType::Belt | EntityType::Line(_) => return None,
    };
    Some(Hologram {
        files,
        scale: 1.0,
        cell: cell_size(x, y),
        centre,
        yaw,
        ok: g.target.blocked.is_none(),
        cells: g.target.cells.iter().map(|&((x, y), free)| (footprint_centre(x, y, 1), free)).collect(),
        ports,
    })
}

/// What the copy machine holds, where it would be laid; or the cells it is about to copy.
fn copy_hologram(g: &Game) -> Option<Hologram> {
    let at = |(x, y): (i32, i32)| footprint_centre(x, y, 1);
    let first = g.target.cells.first()?.0;
    let mut h = Hologram {
        files: Vec::new(),
        scale: scale_at(first.0, first.1),
        cell: cell_size(first.0, first.1),
        centre: at(g.target.cell?),
        yaw: 0.0,
        ok: g.target.copying.as_ref()?.ok,
        cells: g.target.cells.iter().map(|&(cell, free)| (at(cell), free)).collect(),
        ports: Vec::new(),
    };
    let (Some(Copier::Holding(copy)), Some((x, y))) = (&g.copier, g.target.anchor) else { return Some(h) };
    let belts: Vec<_> = copy.pieces.iter().filter(|p| p.ty == EntityType::Belt).map(|p| ((x + p.x, y + p.y), p.dir)).collect();
    let feeds = belt_feeds(g.sim.state(), &belts);
    let mut lines: HashSet<(EntityType, i32, i32)> = copy.pieces.iter().filter(|p| p.ty.is_line()).map(|p| (p.ty, x + p.x, y + p.y)).collect();
    lines.extend(g.sim.state().entities.values().filter(|e| e.ty().is_line()).map(|e| (e.ty(), e.x(), e.y())));
    for p in &copy.pieces {
        let (px, py) = (x + p.x, y + p.y);
        let pos = footprint_centre(px, py, size_of(p.ty)) - h.centre;
        match p.ty {
            EntityType::Machine(m) => h.files.extend(machine_model(m).map(|m| Placed { file: m.file, pos, yaw: yaw_of(p.dir) })),
            EntityType::Belt => h.files.push(Placed { file: belt_model(p.tier.unwrap_or(0), BeltShape::of(feeds[&(px, py)])).file, pos, yaw: yaw_of(p.dir) }),
            EntityType::Line(kind) => {
                let links = std::array::from_fn(|d| lines.contains(&(p.ty, px + DX[d], py + DY[d])));
                h.files.extend(line_models(kind, p.tier.unwrap_or(0), links).into_iter().map(|f| Placed { pos: f.pos * h.scale + pos, ..f }));
            }
        }
    }
    Some(h)
}

/// Every belt or line of a run, joined up, with an arrow at the end of a belt.
fn run_hologram(g: &Game, ty: EntityType, tier: usize, run: &Run, aim: (i32, i32)) -> Hologram {
    let at = |(x, y): (i32, i32)| footprint_centre(x, y, 1);
    let from = run.pieces.first().map_or(aim, |p| p.0);
    let (centre, scale) = (at(from), scale_at(from.0, from.1));
    let mut lines: HashSet<(i32, i32)> = HashSet::new();
    if ty.is_line() {
        lines.extend(run.pieces.iter().map(|p| p.0));
        lines.extend(g.sim.state().entities.values().filter(|e| e.ty() == ty).map(|e| (e.x(), e.y())));
    }
    let mut files = Vec::new();
    let belts = if ty.is_line() { HashMap::new() } else { run_shapes(g, run) };
    for &((x, y), dir) in &run.pieces {
        let pos = at((x, y)) - centre;
        match ty {
            EntityType::Line(kind) => {
                let links = std::array::from_fn(|d| lines.contains(&(x + DX[d], y + DY[d])));
                files.extend(line_models(kind, tier, links).into_iter().map(|f| Placed { pos: f.pos * scale + pos, ..f }));
            }
            _ => files.push(Placed { file: belt_model(tier, belts[&(x, y)]).file, pos, yaw: yaw_of(dir) }),
        }
    }
    let arrow = run.pieces.last().filter(|_| !ty.is_line()).map(|&(cell, dir)| {
        let ahead = Vec3::new(DX[dir as usize] as f32, 0.0, DY[dir as usize] as f32);
        PortMark { kind: PortKind::Out, pos: at(cell) + ahead * cell_size(cell.0, cell.1) * 0.5 + Vec3::Y * ITEM_HEIGHT * scale, yaw: yaw_of(dir), scale: mark_scale(cell.0, cell.1) }
    });
    Hologram {
        files,
        scale,
        cell: cell_size(from.0, from.1),
        centre,
        yaw: 0.0,
        ok: run.problem.is_none(),
        cells: g.target.cells.iter().map(|&(cell, free)| (at(cell), free)).collect(),
        ports: arrow.into_iter().collect(),
    }
}

/// How the belts of a run will look once they are laid, with what already feeds them.
fn run_shapes(g: &Game, run: &Run) -> HashMap<(i32, i32), BeltShape> {
    let mut laid = run.pieces.clone();
    // the belt it continues turns to feed it
    if let Some((cell, quarters)) = run.turned
        && let Some(b) = g.sim.state().entities.values().find_map(|e| if let Entity::Belt(b) = e { Some(b).filter(|b| (b.x, b.y) == cell) } else { None })
    {
        laid.push((cell, (b.dir + quarters) % 4));
    }
    belt_feeds(g.sim.state(), &laid).into_iter().map(|(cell, f)| (cell, BeltShape::of(f))).collect()
}

/// What marks the thing the crosshair points at.
#[derive(Clone, PartialEq, Debug)]
pub struct Highlight {
    /// the red box around what a click would dismantle; with the empty hand nothing gets a box
    /// (Ivan, 2026-12-24)
    pub dismantle: Option<Around>,
    pub ports: Vec<PortMark>,
}

/// A box around a building or a belt.
#[derive(Clone, PartialEq, Debug)]
pub struct Around {
    pub centre: Vec3,
    /// width of the footprint and height, in metres
    pub width: f32,
    pub height: f32,
}

pub fn highlight(g: &Game) -> Option<Highlight> {
    if !gear::at_work(g) || g.hand.is_some() || g.copier.is_some() || g.talking.is_some() {
        return None;
    }
    let id = g.target.entity?;
    if !g.dismantling {
        return Some(Highlight { dismantle: None, ports: port_marks(&g.sim, id) });
    }
    let (x, y, size) = footprint(&g.sim, id)?;
    let around = Around {
        centre: footprint_centre(x, y, size),
        width: size as f32 * cell_size(x, y),
        height: height(g.sim.state().entities[&id].ty()).max(0.4 * scale_at(x, y)),
    };
    Some(Highlight { dismantle: Some(around), ports: Vec::new() })
}
