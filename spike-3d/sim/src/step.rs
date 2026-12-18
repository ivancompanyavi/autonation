//! One tick. Stage order is part of the contract: actions, belts, machine outputs, machine work.

use crate::config::{BELT_TICKS, DEFECT_PER_MILLE, FAKE_GREEN_PER_MILLE, INPUT_BUFFER, def};
use crate::layout::{Layout, side_cell};
use crate::rng;
use crate::types::{Item, ItemKind, Kind, Port, State};

/// Where an item can go from a cell: onto an empty belt, or into a machine with room.
fn accepts(state: &State, layout: &Layout, x: i32, z: i32, item: &Item) -> Option<usize> {
    let i = layout.at(x, z)?;
    let e = &state.entities[i];
    let ok = match e.kind {
        Kind::Belt => e.input.is_empty(),
        _ => match def(e.kind).accepts {
            Some(kinds) => kinds.contains(&item.kind) && e.input.len() < INPUT_BUFFER,
            None => false,
        },
    };
    ok.then_some(i)
}

pub fn belts(state: &mut State, layout: &Layout) {
    for e in state.entities.iter_mut() {
        if e.kind == Kind::Belt && !e.input.is_empty() && e.progress < BELT_TICKS {
            e.progress += 1;
        }
    }
    // Hand items forward. Repeat so a full train moves together; an item that moved
    // this tick has progress 0, so nothing moves twice.
    loop {
        let mut moved = false;
        for i in 0..state.entities.len() {
            let e = &state.entities[i];
            if e.kind != Kind::Belt || e.input.is_empty() || e.progress < BELT_TICKS {
                continue;
            }
            let (dx, dz) = e.dir.delta();
            let (tx, tz) = (e.x + dx, e.z + dz);
            if let Some(t) = accepts(state, layout, tx, tz, &e.input[0]) {
                if t == i {
                    continue;
                }
                let item = state.entities[i].input.remove(0);
                state.entities[i].progress = 0;
                let target = &mut state.entities[t];
                if target.kind == Kind::Belt {
                    target.progress = 0;
                }
                target.input.push(item);
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
}

pub fn machine_outputs(state: &mut State, layout: &Layout) {
    for i in 0..state.entities.len() {
        let e = &state.entities[i];
        let Some((item, port)) = &e.output else { continue };
        let side = match port {
            Port::Out => e.dir,
            Port::Reject => e.dir.cw(),
        };
        let (tx, tz) = side_cell(e.x, e.z, def(e.kind).size, side);
        if let Some(t) = accepts(state, layout, tx, tz, item) {
            let (item, _) = state.entities[i].output.take().unwrap();
            let target = &mut state.entities[t];
            if target.kind == Kind::Belt {
                target.progress = 0;
            }
            target.input.push(item);
        }
    }
}

pub fn machines(state: &mut State) {
    let State { entities, rng: seed, next_id, stats, .. } = state;
    for e in entities.iter_mut() {
        let d = def(e.kind);
        match e.kind {
            Kind::Belt => {}
            Kind::ShipIt => {
                for item in e.input.drain(..) {
                    stats.shipped += 1;
                    if item.defective {
                        stats.bugs_in_production += 1;
                    }
                }
            }
            Kind::Trash => stats.trashed += e.input.drain(..).count() as u32,
            Kind::DataMine | Kind::Coder | Kind::Reviewer => {
                let has_input = e.kind == Kind::DataMine || !e.input.is_empty();
                e.working = e.output.is_none() && has_input;
                if !e.working {
                    continue;
                }
                e.progress += 1;
                if e.progress < d.cycle_ticks {
                    continue;
                }
                e.progress = 0;
                let mut new_id = || {
                    let id = *next_id;
                    *next_id += 1;
                    id
                };
                e.output = Some(match e.kind {
                    Kind::DataMine => (
                        Item { id: new_id(), kind: ItemKind::Data, defective: false, fake_green: false },
                        Port::Out,
                    ),
                    Kind::Coder => {
                        e.input.remove(0);
                        let defective = rng::chance(seed, DEFECT_PER_MILLE);
                        let fake_green = defective && rng::chance(seed, FAKE_GREEN_PER_MILLE);
                        (Item { id: new_id(), kind: ItemKind::Code, defective, fake_green }, Port::Out)
                    }
                    _ => {
                        let item = e.input.remove(0);
                        if item.defective && !item.fake_green {
                            stats.rejected += 1;
                            (item, Port::Reject)
                        } else {
                            (item, Port::Out)
                        }
                    }
                });
            }
        }
    }
}
