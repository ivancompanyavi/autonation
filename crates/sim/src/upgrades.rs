//! The Research view's shop: upgrades bought once with cash, and each funding round's pitch,
//! which closes the round. Model training is a separate track (`start_training`).

use crate::cash::{money, pay};
use crate::config::{milestone, upgrade_def, MilestoneDef, UpgradeDef, UpgradeEffect, BUGS, MILESTONES, UPGRADES};
use crate::types::{GameState, MachineType};
use crate::world::{EventLevel, World};

pub fn owns_upgrade(state: &GameState, id: &str) -> bool {
    state.upgrades.iter().any(|u| u == id)
}

/// Whether an upgrade's gate is open: bought in a campaign, always in a sandbox.
pub fn upgrade_unlocked(state: &GameState, id: &str) -> bool {
    !state.campaign || owns_upgrade(state, id)
}

fn owned(state: &GameState) -> impl Iterator<Item = &'static UpgradeDef> + '_ {
    UPGRADES.iter().filter(move |u| owns_upgrade(state, u.id))
}

/// How much faster bought upgrades make every building of `ty` (1 = no boost).
pub fn upgrade_speed(state: &GameState, ty: MachineType) -> f64 {
    let mut factor = 1.0;
    for u in owned(state) {
        if let UpgradeEffect::Speed { building, factor: f } = u.effect {
            if building == ty {
                factor *= f;
            }
        }
    }
    factor
}

/// Bugs an office stores before it stops.
pub fn bug_storage(state: &GameState) -> f64 {
    let mut n = BUGS.storage;
    for u in owned(state) {
        if let UpgradeEffect::BugStorage { extra } = u.effect {
            n += extra;
        }
    }
    n
}

/// Whether trashes take bugs ("won't fix"): after the upgrade in a campaign, always in a sandbox.
pub fn trash_takes_bugs(state: &GameState) -> bool {
    if !state.campaign {
        return true;
    }
    owned(state).any(|u| u.effect == UpgradeEffect::TrashBugs)
}

/// Whether `u` can be bought now: its round is open and it is not owned yet.
pub fn upgrade_available(state: &GameState, u: &UpgradeDef) -> bool {
    (u.requires_milestone == 0 || state.milestone_reached(u.requires_milestone)) && !owns_upgrade(state, u.id)
}

pub fn buy_upgrade(w: &mut World, id: &str) {
    let Some(u) = upgrade_def(id) else { return w.warn(format!("Unknown upgrade {id}.")) };
    if owns_upgrade(&w.state, id) {
        return w.warn(format!("{} is already bought.", u.name));
    }
    if !upgrade_available(&w.state, u) {
        return w.warn(format!("{} opens with the {} round.", u.name, round_name(u.requires_milestone)));
    }
    if !pay(w, u.price, u.name) {
        return;
    }
    w.state.upgrades.push(id.to_string());
    w.invalidate();
    let price = if w.state.campaign { format!(" for {}", money(u.price)) } else { String::new() };
    w.emit(EventLevel::Success, format!("{} bought{price}: {}", u.name, u.summary));
}

/// The next funding round's pitch, or None once every round is closed.
pub fn next_pitch(state: &GameState) -> Option<&'static MilestoneDef> {
    MILESTONES.iter().find(|m| !state.milestone_reached(m.index))
}

/// Whether the pitch's model requirement is met.
pub fn pitch_model_ready(state: &GameState, m: &MilestoneDef) -> bool {
    m.requires_model.is_none_or(|model| state.model_unlocked(model))
}

/// Buy the next round's pitch: it closes the round and unlocks what the round lists.
pub fn buy_pitch(w: &mut World) {
    let Some(m) = next_pitch(&w.state) else { return w.warn("Every funding round is closed.") };
    if !pitch_model_ready(&w.state, m) {
        return w.warn(format!("{}: train model {} first.", m.name, m.requires_model.unwrap_or("")));
    }
    if !pay(w, m.price, m.name) {
        return;
    }
    close_round(w, m);
}

/// Close a funding round: the company reacts at the end of the tick (valuation, raise, benchmark).
pub fn close_round(w: &mut World, m: &MilestoneDef) {
    if w.state.milestone_reached(m.index) {
        return;
    }
    w.state.milestones_reached.push(m.index);
    w.invalidate();
    let unlocks = if m.unlocks.is_empty() { String::new() } else { format!(" Unlocked: {}.", m.unlocks.join(", ")) };
    w.emit(EventLevel::Success, format!("{} round closed: {}.{unlocks}", m.round, m.name));
    if let Some(n) = m.narration {
        w.narrate(n, EventLevel::Info);
    }
}

fn round_name(index: u32) -> String {
    milestone(index).map(|m| m.round.to_string()).unwrap_or_else(|| format!("milestone {index}"))
}
