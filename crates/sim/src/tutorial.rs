//! Onboarding inside the first funding round: a few steps, each unlocking a few buildings and
//! completing as soon as the map shows it is done. The steps are the TUTORIAL table in config;
//! this module holds the goal checks and the building lock.

use crate::config::{TUTORIAL, TUTORIAL_SKIPPED, TutorialGoal, building, connection};
use crate::jobs::small_types;
use crate::links::link_of;
use crate::types::{EntityType, GameState, LineType, MachineType, TutorialState};
use crate::upgrades::upgrade_unlocked;
use crate::world::{EventLevel, World};

/// Every type the campus toolbar can build, in table order.
pub fn all_types() -> Vec<EntityType> {
    let mut v: Vec<EntityType> = MachineType::ALL
        .iter()
        // the far end of a link comes with its entrance
        .filter(|&&m| building(m).link.is_none_or(|l| l.entrance) && !building(m).small)
        .map(|&m| EntityType::Machine(m))
        .collect();
    v.extend([
        EntityType::Belt,
        EntityType::Line(LineType::PowerLine),
        EntityType::Line(LineType::ComputeLine),
    ]);
    v
}

/// A game that starts without the tutorial (tests, scenarios, old saves): everything is unlocked.
pub fn finished_tutorial() -> TutorialState {
    TutorialState {
        step: TUTORIAL.len(),
        done: true,
        tips_seen: vec![],
        narrated: vec![],
    }
}

pub fn new_tutorial() -> TutorialState {
    TutorialState {
        step: 0,
        done: false,
        tips_seen: vec![],
        narrated: vec![],
    }
}

/// What the player may build right now: what onboarding has shown so far, and, in a campaign,
/// what the funding rounds unlocked.
pub fn unlocked_types(state: &GameState) -> Vec<EntityType> {
    let t = &state.tutorial;
    let shown: Vec<EntityType> = if t.done {
        all_types()
    } else {
        TUTORIAL
            .iter()
            .take(t.step + 1)
            .flat_map(|s| s.unlocks.iter().copied())
            .collect()
    };
    // links join the areas of a campus
    let shown: Vec<EntityType> = shown
        .into_iter()
        .filter(|&ty| link_of(ty).is_none_or(|_| state.campus))
        .collect();
    let small = small_types(state).into_iter().map(EntityType::Machine);
    if !state.campaign {
        return shown.into_iter().chain(small).collect();
    }
    shown
        .into_iter()
        .filter(|&ty| {
            let needs = required_milestone(ty);
            let upgrade = ty.machine().and_then(|m| building(m).requires_upgrade);
            (needs == 0 || state.milestone_reached(needs))
                && upgrade.is_none_or(|u| upgrade_unlocked(state, u))
        })
        .chain(small)
        .collect()
}

/// The milestone a campaign needs before `ty` can be built (0 = from the Garage).
pub fn required_milestone(ty: EntityType) -> u32 {
    match ty {
        EntityType::Belt => 0,
        EntityType::Machine(m) => building(m).requires_milestone.unwrap_or(0),
        line => connection(line)
            .and_then(|c| c.requires_milestone)
            .unwrap_or(0),
    }
}

pub fn is_unlocked(state: &GameState, ty: EntityType) -> bool {
    unlocked_types(state).contains(&ty)
}

/// Whether the map shows a step's goal is met. Read at the end of the tick (stage 5).
fn goal_met(w: &mut World, goal: TutorialGoal) -> bool {
    match goal {
        TutorialGoal::Code => w.state.stats.produced.get("code").copied().unwrap_or(0) > 0,
        TutorialGoal::Ship => w.state.stats.shipped > 0,
        TutorialGoal::Bugs => {
            let layout = w.layout();
            layout.machines.iter().any(|id| {
                let m = w.state.machine(*id).unwrap();
                m.ty == MachineType::BugBash
                    && m.flow
                        .as_ref()
                        .and_then(|f| f.out.get("intermediate"))
                        .copied()
                        .unwrap_or(0)
                        > 0
            })
        }
        TutorialGoal::Seed => w.state.milestone_reached(1),
    }
}

/// Stage 5: advance past every step whose goal is met; the narrator introduces the next one.
pub fn check_tutorial(w: &mut World) {
    if w.state.tutorial.done {
        return;
    }
    let mut advanced = false;
    while w.state.tutorial.step < TUTORIAL.len()
        && goal_met(w, TUTORIAL[w.state.tutorial.step].goal)
    {
        w.state.tutorial.step += 1;
        advanced = true;
    }
    if !advanced {
        return;
    }
    if w.state.tutorial.step >= TUTORIAL.len() {
        w.state.tutorial.done = true;
        w.emit(
            EventLevel::Success,
            "Onboarding complete: every Garage building is unlocked. Funding rounds unlock the rest.",
        );
        return;
    }
    let next = &TUTORIAL[w.state.tutorial.step];
    w.narrate(next.narration, EventLevel::Info);
    w.emit(EventLevel::Info, format!("Next: {}", next.objective));
}

pub fn skip_tutorial(w: &mut World) {
    if w.state.tutorial.done {
        return w.emit(EventLevel::Info, "Onboarding is already over.");
    }
    w.state.tutorial.done = true;
    w.state.tutorial.step = TUTORIAL.len();
    w.narrate(TUTORIAL_SKIPPED, EventLevel::Info);
}

/// Say a one-off narrator line once per game.
pub fn narrate_once(w: &mut World, key: &str, say: impl FnOnce(&mut World)) {
    if w.state.tutorial.narrated.iter().any(|k| k == key) {
        return;
    }
    w.state.tutorial.narrated.push(key.to_string());
    say(w);
}
