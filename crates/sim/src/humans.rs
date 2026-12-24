//! From humans to AI (Design doc): each job is a ladder that a building climbs in place, and there is no way back
//! down. The people themselves are in `staff.rs`.

use crate::config::{LADDERS, LadderStep, building};
use crate::recipes::empty;
use crate::staff::{free_all, posts_of};
use crate::types::MachineType;
use crate::world::World;

#[derive(Clone, Copy, Debug)]
pub struct LadderPosition {
    pub ladder: &'static [LadderStep],
    pub index: usize,
}

/// Where a building stands on a job ladder, if it is on one.
pub fn ladder_position(ty: MachineType) -> Option<LadderPosition> {
    LADDERS.iter().find_map(|ladder| {
        let index = ladder.iter().position(|s| s.ty == ty)?;
        Some(LadderPosition { ladder, index })
    })
}

/// Turn machine `id` into a ladder step in place: same id and place, new job. Whoever it still needs stays;
/// everybody else is free for another post.
pub fn become_step(w: &mut World, id: u32, step: &LadderStep) {
    let newest = w.newest_model();
    let m = w.state.machine_mut(id).expect("a machine climbs the ladder");
    m.ty = step.ty;
    m.recipe = None;
    m.model = building(step.ty).agent.is_some().then_some(newest);
    // Work in progress and buffers belong to the old job; items in them are dropped.
    empty(m);
    let keeps = posts_of(&w.state, w.state.machine(id).unwrap()).filter(|p| !p.optional).map_or(0, |p| p.count);
    let staff = &mut w.state.machine_mut(id).unwrap().staff;
    let freed = staff.split_off(staff.len().min(keeps));
    free_all(&mut w.state, freed);
    w.invalidate();
}
