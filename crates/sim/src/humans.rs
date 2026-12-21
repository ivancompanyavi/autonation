//! Humans (Design doc: "From humans to AI" and "A new first phase built from people"): developers
//! are items, made by universities and used up by offices. Human jobs (senior reviewer, labelling
//! desk, approver) take developers as a crew. Each job is a ladder a building climbs in place.

use crate::config::{DeveloperKind, HUMAN_NAMES, HUMANS, LADDERS, LadderStep, building};
use crate::entities::crew_of_m;
use crate::types::{GameState, Item, MachineEntity, MachineType};
use crate::world::World;

/// The name of the person at a building: stable for the building's life, whatever its ladder step.
pub fn human_name(id: u32) -> &'static str {
    HUMAN_NAMES[(id as usize * 5) % HUMAN_NAMES.len()]
}

/// Whether a crewed building takes this developer into its crew.
pub fn crew_takes(m: &MachineEntity, item: &Item) -> bool {
    match (crew_of_m(m), DeveloperKind::of(item.kind)) {
        (Some(crew), Some(dev)) => crew.accepts.contains(&dev),
        _ => false,
    }
}

/// A crewed building takes a developer from a belt while it has room for another one.
pub fn accept_crew(m: &mut MachineEntity, item: Item) -> bool {
    let crew = m.crew.get_or_insert_with(Vec::new);
    if crew.len() >= HUMANS.crew_buffer {
        return false;
    }
    crew.push(item);
    true
}

/// Before a cycle: a crewed building whose developer is used up takes the next one. Returns
/// whether someone is at work (always true for buildings with no crew).
pub fn staff_cycle(m: &mut MachineEntity) -> bool {
    let Some(crew) = crew_of_m(m) else {
        return true;
    };
    if m.shift.unwrap_or(0) > 0 {
        return true;
    }
    let next = m.crew.as_mut().and_then(|c| {
        if c.is_empty() {
            None
        } else {
            Some(c.remove(0))
        }
    });
    if next.is_none() {
        return false;
    }
    m.shift = Some(crew.cycles);
    true
}

/// After a cycle: the developer at work has one cycle less to go.
pub fn end_shift(m: &mut MachineEntity) {
    if crew_of_m(m).is_some() && m.shift.unwrap_or(0) > 0 {
        m.shift = Some(m.shift.unwrap() - 1);
    }
}

/// Whether a crewed building has nobody at work and nobody waiting.
pub fn unstaffed(m: &MachineEntity) -> bool {
    crew_of_m(m).is_some()
        && m.shift.unwrap_or(0) == 0
        && m.crew.as_ref().is_none_or(|c| c.is_empty())
}

/// Chance that a human approver catches a defect the agent made or missed: the faster the agent, the less they look.
pub fn approver_catch_chance(agent_cycle_ticks: f64) -> f64 {
    (agent_cycle_ticks / HUMANS.approver_attention_ticks).min(1.0)
}

/// Count one code block into the moving average of human work.
pub fn record_work(state: &mut GameState, human_share: f64) {
    let prev = state.stats.human_work.unwrap_or(1.0);
    state.stats.human_work = Some(prev + (human_share - prev) * HUMANS.work_average);
}

/// How much of a block made by `m` counts as human work.
pub fn human_share_of(m: &MachineEntity) -> f64 {
    building(m.ty).human_share.unwrap_or(0.0)
        + if m.approver {
            HUMANS.approver_share
        } else {
            0.0
        }
}

// ------------------------------------------------------------------ the ladder

#[derive(Clone, Copy, Debug)]
pub struct LadderPosition {
    pub ladder: &'static [LadderStep],
    pub index: usize,
}

/// Where a machine stands on a job ladder, if it is on one.
pub fn ladder_position(ty: MachineType, approver: bool) -> Option<LadderPosition> {
    for ladder in LADDERS {
        if let Some(index) = ladder
            .iter()
            .position(|s| s.ty == ty && s.approver == approver)
        {
            return Some(LadderPosition { ladder, index });
        }
    }
    None
}

/// Turn machine `id` into a ladder step in place: same id, place and person; new job.
pub fn become_step(w: &mut World, id: u32, step: &LadderStep) {
    let newest = w.newest_model();
    let m = w
        .state
        .machine_mut(id)
        .expect("a machine climbs the ladder");
    m.ty = step.ty;
    m.approver = step.approver;
    let agent = building(step.ty).agent.is_some();
    if agent && m.model.is_none() {
        m.model = Some(newest);
    }
    if !agent {
        m.model = None;
    }
    // Work in progress and buffers belong to the old job; items in them are dropped.
    m.input.clear();
    m.working.clear();
    m.running = false;
    m.progress = 0.0;
    m.jammed = false;
    if crew_of_m(m).is_none() {
        m.crew = None;
        m.shift = None;
    }
    w.invalidate();
}
