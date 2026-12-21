//! What to draw: every entity with its model and place, items moving on belts, how each machine
//! is doing, and the ports of a building. Read from the sim; the adapter spawns meshes for it.

use std::collections::{HashMap, HashSet};
use std::f32::consts::FRAC_PI_2;

use autonation_sim::config::{BELT_TIERS, PortKind};
use autonation_sim::entities::size_of;
use autonation_sim::inspect::{LiveState, StatusState, machine_status};
use autonation_sim::ports::ports_of;
use autonation_sim::{Dir, Entity, ItemKind, LineType, MachineType, Sim};
use glam::Vec3;

use crate::models::CELL;

/// Which model an entity uses; a change of key means a new model.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ModelKey {
    Machine(MachineType),
    Belt(usize),
    /// kind, tier, and which neighbours (N, E, S, W) the cable runs to
    Line(LineType, usize, [bool; 4]),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Drawn {
    pub id: u32,
    pub key: ModelKey,
    /// centre of the footprint, on the ground
    pub pos: Vec3,
    pub yaw: f32,
}

/// Rotation (around +Y) that turns a model's front (-Z) to face `dir`.
pub fn yaw_of(dir: Dir) -> f32 {
    -(dir as f32) * FRAC_PI_2
}

/// Centre of a size×size footprint whose top-left cell is (x, y), on the ground.
pub fn footprint_centre(x: i32, y: i32, size: i32) -> Vec3 {
    let half = size as f32 / 2.0;
    Vec3::new((x as f32 + half) * CELL, 0.0, (y as f32 + half) * CELL)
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
    st.entities
        .values()
        .map(|e| match e {
            Entity::Machine(m) => Drawn {
                id: m.id,
                key: ModelKey::Machine(m.ty),
                pos: footprint_centre(m.x, m.y, size_of(e.ty())),
                yaw: yaw_of(m.dir),
            },
            Entity::Belt(b) => Drawn { id: b.id, key: ModelKey::Belt(b.tier), pos: footprint_centre(b.x, b.y, 1), yaw: yaw_of(b.dir) },
            Entity::Line(l) => {
                let mut links = [false; 4];
                for d in 0..4 {
                    links[d] = lines.contains(&(l.ty, l.x + DX[d], l.y + DY[d]));
                }
                for &d in plugs.get(&(l.ty, l.x, l.y)).into_iter().flatten() {
                    links[d] = true;
                }
                Drawn { id: l.id, key: ModelKey::Line(l.ty, l.tier, links), pos: footprint_centre(l.x, l.y, 1), yaw: 0.0 }
            }
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ItemDrawn {
    pub id: u32,
    pub kind: ItemKind,
    /// drawn red: a defective code block that is not fake-green (that is the joke)
    pub looks_defective: bool,
    /// on the belt's surface
    pub pos: Vec3,
    /// faces the way the belt runs
    pub yaw: f32,
}

/// Height of a belt's surface, where items ride.
pub const ITEM_HEIGHT: f32 = 0.24;

/// Items on belts, `alpha` of the way into the next tick.
pub fn items(sim: &Sim, alpha: f32) -> Vec<ItemDrawn> {
    let mut out = Vec::new();
    for e in sim.state().entities.values() {
        let Entity::Belt(b) = e else { continue };
        let Some(item) = &b.item else { continue };
        let tpc = BELT_TIERS[b.tier].ticks_per_cell.unwrap_or(10) as f32;
        let progress = b.progress as f32;
        let p = ((progress + if progress < tpc { alpha } else { 0.0 }) / tpc).min(1.0);
        let c = footprint_centre(b.x, b.y, 1);
        let d = b.dir as usize;
        let pos = c + Vec3::new(DX[d] as f32, 0.0, DY[d] as f32) * (p - 0.5) * CELL + Vec3::Y * ITEM_HEIGHT;
        out.push(ItemDrawn { id: item.id, kind: item.kind, looks_defective: item.defective && !item.fake_green, pos, yaw: yaw_of(b.dir) });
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
            PortMark { kind: p.kind, pos: inner + out * (CELL * 0.5 + 0.05) + Vec3::Y * 0.05, yaw: yaw_of(p.side) }
        })
        .collect()
}

/// Footprint (top-left cell and size) of an entity.
pub fn footprint(sim: &Sim, id: u32) -> Option<(i32, i32, i32)> {
    let e = sim.state().entities.get(&id)?;
    Some((e.x(), e.y(), size_of(e.ty())))
}
