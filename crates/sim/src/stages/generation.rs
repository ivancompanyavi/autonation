//! Stage 1: extraction (producers that need no power, e.g. coal mines, receptions and R&D labs), generators taking coal.

use crate::config::{Unit, building};
use crate::entities::{is_extractor, work};
use crate::layout::Layout;
use crate::jobs::next_application;
use crate::samples::lay_samples;
use crate::staff::staff_speed;
use crate::types::{ItemKind, MachineType};
use crate::upgrades::upgrade_speed;
use crate::world::World;

use super::machines::advance_cycle;

pub fn stage_generation(w: &mut World, layout: &Layout) {
    for &id in &layout.machines {
        let m = w.state.machine(id).unwrap();
        let ty = m.ty;
        if !is_extractor(work(m)) && !is_burner(ty) {
            continue;
        }
        w.with_machine(id, |w, m| {
            let def = work(m);
            if is_extractor(def) {
                // Extractors need no power, so they run before the networks are balanced. Upgrades can speed them up.
                let speed = upgrade_speed(&w.state, m.ty) * staff_speed(m);
                let out = def.output.expect("extractors have an output");
                advance_cycle(w, m, speed, |w, m, _| match out {
                    ItemKind::Application => vec![next_application(w, m)],
                    _ => vec![w.new_item(out)],
                });
            } else if is_burner(m.ty) && m.burn <= 0.0 && !m.input.is_empty() {
                // A generator burns one piece of input for `cycle_ticks`, supplying power meanwhile.
                m.input.remove(0);
                m.burn = def.cycle_ticks;
            }
        });
    }
    lay_samples(w);
}

/// Buildings that supply power by burning their input (generators; a power strip needs none).
pub fn is_burner(t: MachineType) -> bool {
    building(t).input.is_some() && building(t).supplies.is_some_and(|s| s.unit == Unit::MW)
}
