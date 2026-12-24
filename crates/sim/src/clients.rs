//! The clients with a name (NAMED_CLIENTS): their orders, how far each is, and what they teach. Campaign games only.
//! An order waits for as long as it takes. What spoils one starts its count again and costs nothing.

use std::collections::HashSet;

use serde::Serialize;

use crate::cash::money;
use crate::config::{ClientDef, NAMED_CLIENTS, OrderGoal, Spoiler, TICKS_PER_MINUTE, building, client, is_taught, milestone, model_order};
use crate::company::standings;
use crate::entities::{needs_compute, needs_power, work};
use crate::types::{ClientOrder, Entity, GameState, ItemKind, LineType, MachineType};
use crate::config::Unit;
use crate::world::{EventLevel, World};

/// How often orders are looked at, in ticks: the biggest factories have thousands of belts to look at.
const EVERY: u64 = 10;

pub fn order<'a>(state: &'a GameState, id: &str) -> Option<&'a ClientOrder> {
    state.orders.iter().find(|o| o.client == id)
}

/// Whether a client has heard of us.
fn is_known(state: &GameState, c: &ClientDef) -> bool {
    state.campaign && state.tutorial.done && state.milestones_reached.len() >= c.round
}

/// Whether the company may use a recipe, for those that clients teach.
pub fn has_learned(state: &GameState, ty: MachineType, recipe: &str) -> bool {
    !state.campaign || !is_taught(ty, recipe) || state.orders.iter().any(|o| o.learned.as_deref() == Some(recipe))
}

/// What a client can teach: the two recipes they know, and the oldest one that an earlier client left untaught.
pub fn lessons(state: &GameState, c: &ClientDef) -> Vec<(MachineType, &'static str)> {
    let free = |r: &(MachineType, &str)| !has_learned(state, r.0, r.1);
    let settled = |o: &ClientOrder| o.learned.is_some() && o.client != c.id;
    let left = state.orders.iter().filter(|o| settled(o)).filter_map(|o| client(&o.client)).flat_map(|c| c.recipes).find(free);
    c.recipes.into_iter().chain(left).collect()
}

/// Take a client's order.
pub fn take_order(w: &mut World, id: &str) {
    let Some(c) = client(id).filter(|c| is_known(&w.state, c)) else {
        return w.warn(format!("{} has no order for us yet.", client(id).map_or("That client", |c| c.name)));
    };
    if order(&w.state, id).is_some() {
        return;
    }
    let since = count(w, c.goal);
    let seen = spoils(w, spoiler(c.goal)).0;
    w.state.orders.push(ClientOrder { client: id.to_string(), since, seen, done: false, learned: None });
    w.emit(EventLevel::Success, format!("Order from {}: {}.", c.name, c.asks));
}

/// Learn one of the recipes of a client whose order is done.
pub fn learn_recipe(w: &mut World, id: &str, recipe: &str) {
    let Some(c) = client(id) else { return };
    if !order(&w.state, id).is_some_and(|o| o.done && o.learned.is_none()) {
        return w.warn(format!("{} has nothing to teach us now.", c.name));
    }
    let Some((ty, _)) = lessons(&w.state, c).into_iter().find(|r| r.1 == recipe) else {
        return w.warn(format!("{} doesn't know that one.", c.name));
    };
    w.state.orders.iter_mut().find(|o| o.client == id).unwrap().learned = Some(recipe.to_string());
    w.invalidate();
    let (b, name) = (building(ty).name, recipe_name(ty, recipe));
    w.emit(EventLevel::Success, format!("Learned from {}: {name}, a recipe of the {}. Choose it in its panel.", c.name, b));
}

fn recipe_name(ty: MachineType, id: &str) -> &'static str {
    building(ty).recipes.iter().find(|r| r.id == id).expect("a recipe of that building").name
}

fn spoiler(goal: OrderGoal) -> Spoiler {
    match goal {
        OrderGoal::Ship { unless, .. } | OrderGoal::Review { unless, .. } => unless,
        OrderGoal::Lead { .. } => Spoiler::Nothing,
    }
}

fn target(goal: OrderGoal) -> u64 {
    match goal {
        OrderGoal::Ship { count, .. } | OrderGoal::Review { count, .. } => count,
        OrderGoal::Lead { .. } => 1,
    }
}

/// What the goal counts, since the company began.
fn count(w: &World, goal: OrderGoal) -> u64 {
    let s = &w.state.stats;
    match goal {
        OrderGoal::Ship { item: Some(kind), .. } => s.products_of(kind),
        OrderGoal::Ship { item: None, .. } => s.shipped,
        OrderGoal::Review { .. } => {
            let by = [MachineType::SeniorDesk, MachineType::Reviewer];
            by.iter().filter_map(|b| s.work.get(&crate::sprints::work_key(*b, ItemKind::Code.key()))).sum()
        }
        OrderGoal::Lead { from } => {
            let leads = |b| standings(b).first().is_some_and(|s| s.ours);
            let late = |id: &str| model_order(id) >= model_order(from);
            w.state.company.leaderboard.as_ref().is_some_and(|b| leads(b) && b.bests.last().is_some_and(|b| late(&b.model))) as u64
        }
    }
}

/// A number that goes up whenever something spoils the order, and whether something does right now.
fn spoils(w: &World, by: Spoiler) -> (u64, bool) {
    let s = &w.state.stats;
    let machines = || w.state.entities.values().filter_map(Entity::as_machine);
    let short = |line: LineType| {
        let fed: HashSet<u32> = w.nets[line as usize].iter().filter(|n| n.ratio > 0.999).flat_map(|n| n.machines.iter().copied()).collect();
        let needs = |d| if line == LineType::PowerLine { needs_power(d) } else { needs_compute(d) };
        // a shop's back room has its own meter
        machines().any(|m| !building(m.ty).small && needs(work(m)) && !fed.contains(&m.id))
    };
    match by {
        Spoiler::Nothing => (0, false),
        Spoiler::Misread => (s.misread, false),
        Spoiler::SentBack => (s.sent_back, false),
        Spoiler::CodeInTheTrash => (s.scrapped, false),
        Spoiler::FullOfBugs => (0, machines().any(|m| m.stall.is_some() && m.bugs.as_ref().is_some_and(|b| b.len() as f64 >= crate::config::BUGS.storage))),
        Spoiler::Tickets(most) => (0, w.state.tickets > most),
        Spoiler::Lying(kind, most) => (0, w.state.entities.values().filter(|e| matches!(e, Entity::Belt(b) if b.item.as_ref().is_some_and(|i| i.kind == kind))).count() > most),
        Spoiler::Shortfall(Unit::TokS) => (0, short(LineType::ComputeLine)),
        Spoiler::Shortfall(_) => (0, short(LineType::PowerLine)),
    }
}

/// End of stage 5: count, start again what was spoiled, and collect from whoever is served.
pub fn update_orders(w: &mut World) {
    if w.state.orders.is_empty() {
        return;
    }
    let income: f64 = w.state.orders.iter().filter(|o| o.done).filter_map(|o| client(&o.client)).map(|c| c.pays).sum();
    w.state.company.cash += income / TICKS_PER_MINUTE as f64;
    if w.state.tick % EVERY != 0 {
        return;
    }
    for i in 0..w.state.orders.len() {
        let o = &w.state.orders[i];
        let Some(c) = client(&o.client).filter(|_| !o.done) else { continue };
        let now = count(w, c.goal);
        let (seen, spoiled) = spoils(w, spoiler(c.goal));
        let o = &mut w.state.orders[i];
        if spoiled || seen > o.seen {
            (o.since, o.seen) = (now, seen);
            continue;
        }
        let made = if matches!(c.goal, OrderGoal::Lead { .. }) { now } else { now.saturating_sub(o.since) };
        if made < target(c.goal) {
            continue;
        }
        o.done = true;
        w.emit(EventLevel::Success, format!("{}: \"{}\" They pay {} a minute from now on, and have a recipe to teach.", c.name, c.done, money(c.pays)));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum OrderStage {
    /// they have not heard of us yet
    Unknown,
    Offered,
    Underway,
    /// done, with a recipe to choose
    Teaching,
    Served,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LessonView {
    pub building: MachineType,
    pub id: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ClientView {
    pub id: &'static str,
    pub name: &'static str,
    pub stage: OrderStage,
    /// the round that brings them, while they are unknown
    pub opens_at: Option<&'static str>,
    pub asks: &'static str,
    pub count: u64,
    pub target: u64,
    pub pays: f64,
    /// what they can teach now, or would
    pub lessons: Vec<LessonView>,
    /// what they taught
    pub learned: Option<&'static str>,
}

/// Every client, in the order they come. Empty in a sandbox.
pub fn clients_view(w: &World) -> Vec<ClientView> {
    let st = &w.state;
    let view = |c: &'static ClientDef| {
        let o = order(st, c.id);
        let stage = match o {
            None if is_known(st, c) => OrderStage::Offered,
            None => OrderStage::Unknown,
            Some(o) if !o.done => OrderStage::Underway,
            Some(o) if o.learned.is_none() => OrderStage::Teaching,
            Some(_) => OrderStage::Served,
        };
        let target = target(c.goal);
        let count = match (stage, c.goal) {
            (OrderStage::Unknown | OrderStage::Offered, _) => 0,
            (OrderStage::Underway, OrderGoal::Lead { .. }) => 0,
            (OrderStage::Underway, _) => count(w, c.goal).saturating_sub(o.unwrap().since).min(target),
            _ => target,
        };
        let lesson = |(ty, id): (MachineType, &str)| {
            let r = building(ty).recipes.iter().find(|r| r.id == id).expect("a recipe of that building");
            LessonView { building: ty, id: r.id, name: r.name, summary: r.work.summary }
        };
        let learned = o.and_then(|o| o.learned.as_deref()).and_then(|id| NAMED_CLIENTS.iter().flat_map(|c| c.recipes).find(|r| r.1 == id));
        ClientView {
            id: c.id,
            name: c.name,
            stage,
            opens_at: (stage == OrderStage::Unknown).then(|| milestone(c.round as u32).map_or("the Garage", |m| m.round)),
            asks: c.asks,
            count,
            target,
            pays: c.pays,
            lessons: lessons(st, c).into_iter().map(lesson).collect(),
            learned: learned.map(|(ty, id)| recipe_name(ty, id)),
        }
    };
    if st.campaign { NAMED_CLIENTS.iter().map(view).collect() } else { vec![] }
}
