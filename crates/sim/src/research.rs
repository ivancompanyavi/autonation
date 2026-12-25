//! Research (Design doc, "Research is a line of its own"): R&D labs write papers, offices turn them into research
//! points, and points pay for the upgrades that have a `research` in the UPGRADES table. A subject opens the first
//! time the factory comes across what it is about.

use crate::config::{AgentRole, Finding, MAIN_MODELS, Narration, SUBJECTS, SubjectDef, TICKS_PER_SECOND, building, model_order, remark_voice};
use crate::entities::work;
use crate::types::{GameState, ItemKind, MachineEntity, StallReason};
use crate::world::{EventLevel, World};

/// Seconds a machine has to wait for a full belt before anybody calls it a bottleneck.
const NOTICED_AFTER: u32 = 5;

pub fn subject(about: Finding) -> &'static SubjectDef {
    SUBJECTS.iter().find(|s| s.about == about).expect("every finding has a subject")
}

/// Whether research into it can be done. A sandbox knows everything.
pub fn known(state: &GameState, about: Finding) -> bool {
    !state.campaign || state.findings.contains(&about)
}

/// Once a second, look whether the factory has come across something new.
pub fn look_for_findings(w: &mut World) {
    if !w.state.campaign || w.state.tick % TICKS_PER_SECOND as u64 != 0 {
        return;
    }
    for s in SUBJECTS {
        let reached = s.from_milestone == 0 || w.state.milestone_reached(s.from_milestone);
        if !reached || w.state.findings.contains(&s.about) || !came_across(&w.state, s.about) {
            continue;
        }
        w.state.findings.push(s.about);
        w.emit(EventLevel::Success, format!("New subject for research: {}.", s.name.to_lowercase()));
        let voice = remark_voice(w.state.milestones_reached.len());
        w.narrate(Narration { voice, text: s.text }, EventLevel::Info);
    }
}

fn came_across(state: &GameState, about: Finding) -> bool {
    let stats = &state.stats;
    match about {
        Finding::Paper => stats.produced_of(ItemKind::Paper) > 0,
        Finding::FullBelt => machines(state).any(|m| {
            !work(m).routes && m.stall == Some(StallReason::Blocked) && m.stall_ticks.unwrap_or(0) >= NOTICED_AFTER * TICKS_PER_SECOND
        }),
        Finding::Agent => machines(state).any(|m| building(m.ty).agent == Some(AgentRole::Coder) && has_run(m)),
        Finding::Ticket => stats.answered > 0,
        Finding::Successor => state.model_unlocked("3.0"),
        Finding::LaterModel => {
            let late = |m: &str| model_order(m) as usize >= MAIN_MODELS.len();
            machines(state).any(|m| m.model.as_deref().is_some_and(late) && has_run(m))
        }
    }
}

fn machines(state: &GameState) -> impl Iterator<Item = &MachineEntity> {
    state.entities.values().filter_map(|e| e.as_machine())
}

/// It has sent something on.
fn has_run(m: &MachineEntity) -> bool {
    m.flow.as_ref().is_some_and(|f| !f.out.is_empty())
}
