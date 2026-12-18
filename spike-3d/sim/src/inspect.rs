//! Read-only views for UIs. A client draws only what these report.

use crate::config::{BELT_TICKS, CELL_METRES, INPUT_BUFFER, TICKS_PER_SECOND, def};
use crate::layout::Layout;
use crate::types::{Entity, ItemKind, Kind, Port, State};

/// An item on a belt, in cell units (cell centres at .5), ready to draw.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemView {
    pub id: u32,
    pub kind: ItemKind,
    /// True only for defects anyone can see. Fake-green blocks report false.
    pub looks_defective: bool,
    pub x: f32,
    pub z: f32,
}

/// `alpha` is the fraction of a tick since the last step, for smooth motion.
pub fn items(state: &State, alpha: f32) -> Vec<ItemView> {
    let mut out = Vec::new();
    for e in &state.entities {
        if e.kind != Kind::Belt {
            continue;
        }
        let Some(item) = e.input.first() else { continue };
        let ticks = (e.progress as f32 + alpha).min(BELT_TICKS as f32);
        let t = ticks / BELT_TICKS as f32 - 0.5;
        let (dx, dz) = e.dir.delta();
        out.push(ItemView {
            id: item.id,
            kind: item.kind,
            looks_defective: item.defective && !item.fake_green,
            x: e.x as f32 + 0.5 + dx as f32 * t,
            z: e.z as f32 + 0.5 + dz as f32 * t,
        });
    }
    out
}

/// Height in metres of whatever solid thing stands on a cell, for walking into it.
pub fn solid_height(state: &State, layout: &Layout, x: i32, z: i32) -> Option<f32> {
    let e = &state.entities[layout.at(x, z)?];
    let d = def(e.kind);
    d.solid.then_some(d.height_m)
}

pub struct Inspection {
    pub name: &'static str,
    pub status: String,
    pub lines: Vec<String>,
}

pub fn inspect(e: &Entity) -> Inspection {
    let d = def(e.kind);
    let secs = |ticks: u32| ticks as f32 / TICKS_PER_SECOND as f32;
    let mut lines = Vec::new();
    let status = match e.kind {
        Kind::Belt => {
            lines.push(format!("Moves {:.0} items/s", TICKS_PER_SECOND as f32 / BELT_TICKS as f32));
            if e.input.is_empty() {
                "Empty".into()
            } else if e.progress >= BELT_TICKS {
                "Blocked: nothing takes the item ahead".into()
            } else {
                "Moving".into()
            }
        }
        Kind::ShipIt | Kind::Trash => {
            lines.push("Takes everything it is given".into());
            "Ready".into()
        }
        _ => {
            lines.push(format!("Cycle {:.1} s", secs(d.cycle_ticks)));
            if d.accepts.is_some() {
                lines.push(format!("Input {}/{}", e.input.len(), INPUT_BUFFER));
            }
            if d.has_reject {
                lines.push("Rejects defects it can see, to its right".into());
            }
            match (&e.output, e.working) {
                (Some((_, Port::Reject)), _) => "Blocked: reject output is full".into(),
                (Some(_), _) => "Blocked: output is full".into(),
                (None, true) => format!("Working {:.0}%", 100.0 * e.progress as f32 / d.cycle_ticks as f32),
                (None, false) => "Waiting for input".into(),
            }
        }
    };
    Inspection { name: d.name, status, lines }
}

/// Size of the map in metres, for cameras and bounds.
pub fn cell_metres() -> f32 {
    CELL_METRES
}

/// How a machine feels, for faces and colours. Decided here so every client agrees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Working,
    Idle,
    Blocked,
}

pub fn mood(e: &Entity) -> Mood {
    match e.kind {
        Kind::Belt => {
            if !e.input.is_empty() && e.progress >= BELT_TICKS {
                Mood::Blocked
            } else if e.input.is_empty() {
                Mood::Idle
            } else {
                Mood::Working
            }
        }
        Kind::ShipIt | Kind::Trash => Mood::Working,
        _ if e.output.is_some() => Mood::Blocked,
        _ if e.working => Mood::Working,
        _ => Mood::Idle,
    }
}
