//! The sprints of a round (the SPRINTS table): which one is running, how far it is, and what the ones that are over
//! have opened. They run one after the other, in campaign games. A round that is closed has all of its behind it.

use crate::cash::{charges, money};
use crate::config::{DEMOS_SINCE, Narration, Opens, REVIEWS_SINCE, RecipeDef, SPRINTS, SprintDef, SprintGoal, Unit, building, remark_voice};
use crate::entities::work;
use crate::inspect::describe_machine;
use crate::staff::unstaffed;
use crate::types::{Entity, GameState, Item, ItemKind, MachineEntity, MachineType};
use crate::world::{EventLevel, World};

fn is_done(state: &GameState, s: &SprintDef) -> bool {
    state.milestones_reached.len() > s.round || state.sprints.done.iter().any(|d| d == s.id)
}

/// Whether a sprint is behind us. A sandbox has none.
pub fn is_over(state: &GameState, id: &str) -> bool {
    state.campaign && SPRINTS.iter().any(|s| s.id == id && is_done(state, s))
}

/// The sprint that opens something, if one does.
pub fn opener(what: Opens, round: usize) -> Option<&'static SprintDef> {
    SPRINTS.iter().find(|s| s.opens.contains(&what) && (what != Opens::Pitch || s.round == round))
}

/// Whether the sprints have opened it. (Rounds and areas are checked elsewhere.)
pub fn is_open(state: &GameState, what: Opens) -> bool {
    !state.campaign || opener(what, state.milestones_reached.len()).is_none_or(|s| is_done(state, s))
}

/// The last sprint to have opened recipes, and those recipes with the building that has each.
pub fn newest_recipes(state: &GameState) -> Option<(&'static SprintDef, Vec<(MachineType, &'static RecipeDef)>)> {
    let opened = |s: &'static SprintDef| -> Vec<(MachineType, &'static RecipeDef)> {
        let recipe = |o: &Opens| if let Opens::Recipe(ty, id) = *o { building(ty).recipes.iter().find(|r| r.id == id).map(|r| (ty, r)) } else { None };
        s.opens.iter().filter_map(recipe).collect()
    };
    let over = SPRINTS.iter().rev().filter(|s| state.campaign && is_done(state, s));
    over.map(|s| (s, opened(s))).find(|(_, all)| !all.is_empty())
}

/// How something that no sprint has opened yet does, or None if it is open.
pub fn opens_when(state: &GameState, what: Opens) -> Option<String> {
    let s = opener(what, state.milestones_reached.len()).filter(|_| !is_open(state, what))?;
    Some(if current(state).is_some_and(|c| c.id == s.id) { format!("Opens with this sprint: {}", lower(s.asks)) } else { format!("Opens with the sprint \"{}\"", s.name) })
}

fn lower(text: &str) -> String {
    let mut c = text.chars();
    c.next().map_or(String::new(), |first| first.to_lowercase().chain(c).collect())
}

/// The sprint that is running, or None between the last one of a round and its pitch.
pub fn current(state: &GameState) -> Option<&'static SprintDef> {
    let round = state.milestones_reached.len();
    SPRINTS.iter().find(|s| state.campaign && s.round == round && !is_done(state, s))
}

/// The sprints of a round, in order.
pub fn of_round(round: usize) -> impl Iterator<Item = &'static SprintDef> {
    SPRINTS.iter().filter(move |s| s.round == round)
}

/// Count every sprint of the round being played as done: for scenarios and tests that start in the middle.
pub fn finish_sprints(state: &mut GameState) {
    let round = state.milestones_reached.len();
    state.sprints.done = of_round(round).map(|s| s.id.to_string()).collect();
    state.sprints.since = None;
}

/// How far the running sprint is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SprintView {
    pub def: &'static SprintDef,
    /// its number in the round, from 1, and how many the round has
    pub number: usize,
    pub of: usize,
    pub count: u64,
    pub target: u64,
    pub done: bool,
}

pub fn sprint_view(w: &mut World) -> Option<SprintView> {
    let def = current(&w.state)?;
    let since = w.state.sprints.since.unwrap_or(0);
    let (total, target) = (measure(w, def.goal), target(def.goal));
    let count = if counts(def.goal) { total.saturating_sub(since) } else { total }.min(target);
    let also = match def.goal {
        SprintGoal::ShipWith { building, at_work, .. } => working(w, building).count() >= at_work,
        SprintGoal::HandOver { nobody_in, .. } => !people_at(w, nobody_in),
        _ => true,
    };
    let number = of_round(def.round).position(|s| s.id == def.id).unwrap() + 1;
    Some(SprintView { def, number, of: of_round(def.round).count(), count, target, done: count >= target && also })
}

/// Goals that count things from the moment the sprint begins. The others are so or not.
fn counts(goal: SprintGoal) -> bool {
    matches!(goal, SprintGoal::Ship { .. } | SprintGoal::ShipWith { .. } | SprintGoal::Work { .. } | SprintGoal::HandOver { .. } | SprintGoal::Tickets { .. })
}

fn target(goal: SprintGoal) -> u64 {
    match goal {
        SprintGoal::Ship { count, .. } | SprintGoal::ShipWith { count, .. } | SprintGoal::Work { count, .. } | SprintGoal::HandOver { count, .. } | SprintGoal::Tickets { count } => count,
        SprintGoal::Compute { tok_s } => tok_s as u64,
        SprintGoal::Model { .. } => 1,
    }
}

fn measure(w: &mut World, goal: SprintGoal) -> u64 {
    match goal {
        SprintGoal::Ship { item, .. } | SprintGoal::ShipWith { item, .. } => w.state.stats.products_of(item),
        SprintGoal::Work { by, item, .. } | SprintGoal::HandOver { by, item, .. } => by.iter().filter_map(|b| w.state.stats.work.get(&work_key(*b, item.key()))).sum(),
        SprintGoal::Tickets { .. } => w.state.stats.answered,
        SprintGoal::Compute { .. } => {
            // what servers give, whether or not a line leads away from them yet
            let servers: Vec<u32> = machines(w).filter(|m| !building(m.ty).small && work(m).supplies.is_some_and(|s| s.unit == Unit::TokS)).map(|m| m.id).collect();
            let all: f64 = servers.into_iter().filter_map(|id| describe_machine(w, id)?.supplies).map(|s| s.amount).sum();
            (all + 1e-6) as u64
        }
        SprintGoal::Model { model } => w.state.model_unlocked(model) as u64,
    }
}

fn machines(w: &World) -> impl Iterator<Item = &MachineEntity> {
    w.state.entities.values().filter_map(|e| e.as_machine())
}

/// Buildings of a type that have somebody in them, doing what the type is for.
pub fn working(w: &World, ty: MachineType) -> impl Iterator<Item = &MachineEntity> {
    machines(w).filter(move |m| (m.ty == ty || ty == MachineType::Office && m.ty == MachineType::CopilotDesk) && !unstaffed(m) && work(m).output == building(m.ty).output && work(m).writes_code.is_some() == building(m.ty).writes_code.is_some())
}

/// Whether anybody still works in one of these places, doing its job. Offices that do
/// research count with the R&D lab.
pub fn people_at(w: &World, places: &[MachineType]) -> bool {
    machines(w).any(|m| {
        let paper = work(m).points.is_some() || work(m).output == Some(ItemKind::ReviewedPaper);
        (if paper { places.contains(&MachineType::Lab) } else { places.contains(&m.ty) }) && !m.staff.is_empty()
    })
}

/// Under which `stats.work` keeps what buildings of a type send on.
pub fn work_key(ty: MachineType, item: &str) -> String {
    format!("{}:{item}", ty.key())
}

/// A new rule doesn't count for what was already on its way when it came, or it would jam every line in the company.
fn let_through(state: &mut GameState, kind: ItemKind) {
    for e in state.entities.values_mut() {
        let items: Vec<&mut Item> = match e {
            Entity::Belt(b) => b.item.iter_mut().collect(),
            Entity::Machine(m) => m.output.iter_mut().chain(m.carrying.iter_mut().flatten().map(|c| &mut c.item)).collect(),
            Entity::Line(_) => vec![],
        };
        for i in items.into_iter().filter(|i| i.kind == kind) {
            i.validated = true;
        }
    }
}

/// End of stage 5: finish the running sprint when what it asks for is there, and begin the next one.
pub fn update_sprints(w: &mut World) {
    if !w.state.tutorial.done {
        return; // the first one begins with the company, and is over at the earliest when onboarding is
    }
    let Some(def) = current(&w.state) else { return };
    if w.state.sprints.since.is_none() {
        let begun = if w.state.sprints.done.is_empty() && def.round == 0 { 0 } else { measure(w, def.goal) };
        w.state.sprints.since = Some(begun);
    }
    if !sprint_view(w).is_some_and(|v| v.done) {
        return;
    }
    w.state.sprints.done.push(def.id.to_string());
    w.state.sprints.since = current(&w.state).map(|next| measure(w, next.goal));
    match def.id {
        REVIEWS_SINCE => let_through(&mut w.state, ItemKind::Code),
        DEMOS_SINCE => let_through(&mut w.state, ItemKind::Feature),
        _ => {}
    }
    w.invalidate();
    let mut said = format!("Sprint \"{}\" done.", def.name);
    if charges(&w.state) {
        w.state.company.cash += def.pays;
        said += &format!(" The client pays {}.", money(def.pays));
    }
    said += &format!(" Now open: {}.", def.opens.iter().map(|o| words(*o)).collect::<Vec<_>>().join(", "));
    w.emit(EventLevel::Success, said);
    let voice = remark_voice(def.round);
    w.narrate(Narration { voice, text: def.done }, EventLevel::Info);
}

/// What a sprint opens, for the player.
pub fn words(o: Opens) -> String {
    match o {
        Opens::Building(ty) => building(ty).name.to_string(),
        Opens::Recipe(ty, id) => {
            let recipe = building(ty).recipes.iter().find(|r| r.id == id).expect("a recipe of that building");
            format!("{} ({} recipe)", recipe.name, building(ty).name)
        }
        Opens::Level(l) => format!("{}s at Hire & Sons", l.def().name),
        Opens::Pitch => "the next pitch".to_string(),
    }
}
