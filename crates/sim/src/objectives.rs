//! How far the player is with what there is to do in the current sprint (the OBJECTIVES table in config).
//! Everything is read off the state and nothing is saved: an objective is done when the factory says so.

use crate::areas::{area, area_at};
use crate::cash::{charges, price_of, research_price};
use crate::config::{MILESTONES, OBJECTIVES, ObjectiveDef, ObjectiveGoal, RESEARCH, STARTING_ROUND, Unit, building, upgrade_def};
use crate::recipes::does;
use crate::sprints::{SprintView, of_round, sprint_view};
use crate::staff::unstaffed;
use crate::types::{ItemKind, LineType, MachineEntity, MachineType};
use crate::upgrades::{next_pitch, owns_upgrade, pitch_product};
use crate::world::World;

#[derive(Clone, Debug, PartialEq)]
pub struct ObjectiveView {
    pub goal: ObjectiveGoal,
    pub text: String,
    pub how: String,
    pub done: bool,
    /// onboarding has opened what it needs
    pub open: bool,
    /// how many of how many, where it counts something
    pub count: Option<(u64, u64)>,
    /// $ it takes, in a game that charges
    pub price: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObjectivesView {
    /// the round being played
    pub round: &'static str,
    /// the sprint being played; None once only the pitch is left
    pub sprint: Option<SprintView>,
    /// in an order that works; the player may do them in any other
    pub all: Vec<ObjectiveView>,
}

impl ObjectivesView {
    /// The one to do now: the first that is not done.
    pub fn current(&self) -> Option<&ObjectiveView> {
        self.all.iter().find(|o| !o.done).filter(|o| o.open)
    }

    pub fn done(&self) -> usize {
        self.all.iter().filter(|o| o.done).count()
    }
}

/// What there is to do in the sprint being played, or None in a sandbox.
pub fn objectives_view(w: &mut World) -> Option<ObjectivesView> {
    if !w.state.campaign || !w.state.campus {
        return None;
    }
    let closed = w.state.milestones_reached.len();
    let round = MILESTONES.iter().rev().find(|m| w.state.milestone_reached(m.index)).map_or(STARTING_ROUND, |m| m.round);
    let step = if w.state.tutorial.done { usize::MAX } else { w.state.tutorial.step };
    let sprint = sprint_view(w);
    let at = sprint.map_or(of_round(closed).count(), |s| s.number - 1);
    let mut all = list_of(w, closed, at);
    all.iter_mut().zip(entries(closed, at)).for_each(|(o, def)| o.open = def.step <= step);
    if let Some(s) = sprint {
        let how = "It counts by itself while the line runs. If it goes slowly, look for a machine with a red lamp, or for the slowest room.";
        let mut last = view(w, ObjectiveGoal::Sprint, s.def.asks.into(), how.into(), w.state.tutorial.done);
        last.count = (s.target > 1).then_some((s.count, s.target));
        all.push(last);
    }
    // Once what the sprint asks for gets made, the factory works, whichever way the player built it. (Features
    // ship from the start, so in the Garage each step counts.)
    if closed > 0 && sprint.is_some_and(|s| s.target > 1 && s.count > 0) {
        all.iter_mut().filter(|o| is_building(o.goal)).for_each(|o| (o.done, o.price) = (true, None));
    }
    // There is no last model: one training run and one score at a time.
    if closed == MILESTONES.len() && all.iter().all(|o| o.done) {
        let newest = w.newest_model();
        if let Some(r) = RESEARCH.iter().find(|r| r.unlocks_model == newest) {
            let how = "Run it in a coder pod or a hive that has everything it needs.";
            all.push(view(w, ObjectiveGoal::Score { model: r.unlocks_model }, format!("Put model {newest} on the benchmark"), how.into(), true));
        }
        if let Some(r) = RESEARCH.iter().find(|r| r.after == Some(newest.as_str())) {
            let how = "Smarter than the smartest ever. It needs more power and compute than the last one.";
            all.push(view(w, ObjectiveGoal::Train { model: r.unlocks_model }, format!("Train model {}", r.unlocks_model), how.into(), true));
        }
    }
    Some(ObjectivesView { round, sprint, all })
}

/// Whether the newest model has its score on the benchmark.
pub fn newest_scored(w: &mut World) -> bool {
    let newest = w.newest_model();
    w.state.company.leaderboard.as_ref().is_some_and(|l| l.bests.iter().any(|b| b.model == newest))
}

fn entries(round: usize, sprint: usize) -> impl Iterator<Item = &'static ObjectiveDef> {
    OBJECTIVES.iter().filter(move |o| o.round == round && o.sprint == sprint)
}

/// The objectives of one sprint, whether it is the one being played or not.
pub fn list_of(w: &mut World, round: usize, sprint: usize) -> Vec<ObjectiveView> {
    entries(round, sprint).map(|def| view(w, def.goal, def.text.into(), def.how.into(), true)).collect()
}

/// It asks for a part of the factory, not for something to buy or to sell.
fn is_building(goal: ObjectiveGoal) -> bool {
    use ObjectiveGoal as G;
    matches!(goal, G::Stand { .. } | G::Run { .. } | G::Hire { .. } | G::PowerFor { .. } | G::StandIn { .. } | G::Feed { .. } | G::Power { .. } | G::Compute { .. } | G::Make { .. })
}

fn view(w: &mut World, goal: ObjectiveGoal, text: String, how: String, open: bool) -> ObjectiveView {
    let done = met(w, goal);
    ObjectiveView { goal, text, how, done, open, count: count(w, goal), price: price(w, goal).filter(|_| !done) }
}

fn price(w: &World, goal: ObjectiveGoal) -> Option<f64> {
    if !charges(&w.state) {
        return None;
    }
    match goal {
        ObjectiveGoal::Own { upgrade } => upgrade_def(upgrade).map(|u| u.price),
        ObjectiveGoal::Stand { building, .. } | ObjectiveGoal::Run { building, .. } | ObjectiveGoal::StandIn { building, .. } => Some(price_of(building.into(), 0)),
        ObjectiveGoal::Train { model } => RESEARCH.iter().find(|r| r.unlocks_model == model).map(|r| research_price(r.id)),
        ObjectiveGoal::Pitch => next_pitch(&w.state).map(|m| m.price),
        _ => None,
    }
}

fn count(w: &World, goal: ObjectiveGoal) -> Option<(u64, u64)> {
    match goal {
        ObjectiveGoal::Ship => next_pitch(&w.state).and_then(|m| pitch_product(&w.state, m)).map(|p| (p.shipped, p.count)),
        ObjectiveGoal::Stand { building, count } if count > 1 => Some(((standing(w, building).count()).min(count) as u64, count as u64)),
        ObjectiveGoal::Hire { building, recipe, count } if count > 1 => Some((staffed(w, building, recipe).min(count) as u64, count as u64)),
        ObjectiveGoal::Make { item, count } if count > 1 => Some((made(w, item).min(count), count)),
        _ => None,
    }
}

/// The buildings that count as `ty`: a GPU hall is a server.
fn standing(w: &World, ty: MachineType) -> impl Iterator<Item = &MachineEntity> {
    let counts = move |m: &&MachineEntity| m.ty == ty || building(m.ty).upgrades_as == Some(ty);
    w.state.entities.values().filter_map(|e| e.as_machine()).filter(counts)
}

/// How many of a building have somebody in them. Whoever writes code with a Copilot writes code.
fn staffed(w: &World, ty: MachineType, recipe: Option<&str>) -> usize {
    let copilot = recipe == Some(building(ty).recipes.first().map_or("", |r| r.id)) && ty == MachineType::Office;
    let all = w.state.entities.values().filter_map(|e| e.as_machine());
    let set = |m: &&MachineEntity| m.ty == ty && recipe.is_none_or(|id| does(m, id));
    all.filter(|m| !unstaffed(m) && (set(m) || copilot && m.ty == MachineType::CopilotDesk)).count()
}

fn made(w: &World, item: ItemKind) -> u64 {
    w.state.stats.produced.get(item.key()).copied().unwrap_or(0)
}

fn met(w: &mut World, goal: ObjectiveGoal) -> bool {
    match goal {
        ObjectiveGoal::Own { upgrade } => owns_upgrade(&w.state, upgrade),
        ObjectiveGoal::Stand { building, count } => standing(w, building).count() >= count,
        ObjectiveGoal::StandIn { building, area: id } => {
            let Some(a) = area(id) else { return false };
            standing(w, building).any(|m| area_at(m.x, m.y).is_some_and(|at| at.id == a.id))
        }
        ObjectiveGoal::Feed { item, to } => standing(w, to).any(|m| m.flow.as_ref().and_then(|f| f.inp.get(item.key())).is_some_and(|n| *n > 0)),
        ObjectiveGoal::Run { building, recipe } => standing(w, building).any(|m| does(m, recipe)),
        ObjectiveGoal::Hire { building, recipe, count } => staffed(w, building, recipe) >= count,
        ObjectiveGoal::Nobody { building } => !crate::sprints::people_at(w, &[building]),
        // a sprint that is done makes way for the next one's list
        ObjectiveGoal::Sprint => false,
        ObjectiveGoal::PowerFor { building, recipe } => supplied(w, building, Some(recipe), LineType::PowerLine, Unit::MW),
        ObjectiveGoal::Power { building } => supplied(w, building, None, LineType::PowerLine, Unit::MW),
        ObjectiveGoal::Compute { building } => supplied(w, building, None, LineType::ComputeLine, Unit::TokS),
        ObjectiveGoal::Make { item, count } => made(w, item) >= count,
        ObjectiveGoal::Train { model } => w.state.model_unlocked(model),
        ObjectiveGoal::Score { model } => w.state.company.leaderboard.as_ref().is_some_and(|l| l.bests.iter().any(|b| b.model == model)),
        ObjectiveGoal::Ship => next_pitch(&w.state).and_then(|m| pitch_product(&w.state, m)).is_none_or(|p| p.ready),
        // closing the round brings the next round's list
        ObjectiveGoal::Pitch => false,
    }
}

/// Whether one of these is on a network that something supplies, whatever it is short of right now: running
/// out of coal for a moment does not undo the work.
fn supplied(w: &mut World, ty: MachineType, recipe: Option<&str>, line: LineType, unit: Unit) -> bool {
    let ids: Vec<u32> = standing(w, ty).filter(|m| recipe.is_none_or(|id| does(m, id))).map(|m| m.id).collect();
    ids.into_iter().any(|id| {
        let on = w.network_of(id, line).map(|n| n.machines).unwrap_or_default();
        on.iter().any(|m| w.state.machine(*m).and_then(|m| building(m.ty).supplies).is_some_and(|s| s.unit == unit))
    })
}
