//! End of stage 4: record why each machine is not working, and for how long. Bookkeeping only: it
//! changes no item, cycle or network, so it never alters what the line produces.

use crate::entities::{has_inputs, needs_compute, needs_power, work};
use crate::layout::Layout;
use crate::staff::unstaffed;
use crate::types::{LineType, StallReason};
use crate::world::World;

use super::generation::is_burner;
use super::machines::{has_room, has_tickets, model_ready};

pub fn stall_reason(w: &mut World, id: u32) -> Option<StallReason> {
    let m = w.state.machine(id)?;
    let (ty, def) = (m.ty, work(m));
    let power = if needs_power(def) {
        w.ratio_of(id, LineType::PowerLine).unwrap_or(0.0)
    } else {
        1.0
    };
    let compute = if needs_compute(def) {
        w.ratio_of(id, LineType::ComputeLine).unwrap_or(0.0)
    } else {
        1.0
    };
    let m = w.state.machine(id)?;
    if def.sink.is_some() {
        return None; // sinks just wait, that is their job
    }
    if def.routes {
        // it only passes items on: with none to pass on, nothing is wrong
        return (!m.output.is_empty()).then_some(StallReason::Blocked);
    }
    if def.link.is_some() {
        let stuck = m.carrying.as_ref().and_then(|c| c.first()).is_some_and(|c| c.left == 0);
        return stuck.then_some(StallReason::Blocked);
    }
    if m.jammed {
        return Some(StallReason::Jammed);
    }
    if unstaffed(m) {
        return Some(StallReason::NoStaff);
    }
    if power == 0.0 {
        return Some(StallReason::NoPower);
    }
    if compute == 0.0 {
        return Some(StallReason::NoCompute);
    }
    if !m.running && !has_room(m) && (def.input.is_some() || def.output.is_some()) {
        return Some(StallReason::Blocked);
    }
    if is_burner(ty) {
        return if m.burn > 0.0 || !m.input.is_empty() {
            None
        } else {
            Some(StallReason::Starved)
        };
    }
    if def.labels_training.is_some() && w.state.training.is_none() && !m.running {
        return Some(StallReason::Starved);
    }
    if !model_ready(w, def) || !m.running && !has_tickets(w, def) {
        return Some(StallReason::Starved);
    }
    if def.input.is_some() && !m.running && !has_inputs(m) {
        return Some(StallReason::Starved);
    }
    None
}

pub fn track_stalls(w: &mut World, layout: &Layout) {
    for &id in &layout.machines {
        let reason = stall_reason(w, id);
        let m = w.state.machine_mut(id).unwrap();
        match reason {
            None => {
                m.stall = None;
                m.stall_ticks = None;
            }
            Some(r) if Some(r) == m.stall => m.stall_ticks = Some(m.stall_ticks.unwrap_or(0) + 1),
            Some(r) => {
                m.stall = Some(r);
                m.stall_ticks = Some(1);
            }
        }
    }
}
