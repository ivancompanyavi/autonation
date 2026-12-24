//! The people of the company (Design doc, "People are hired"): hired once at Hire & Sons, put in a post, moved to
//! another one or let go. Nobody is used up. Whoever has no post waits on the bench (`GameState.bench`).

use crate::cash::pay;
use crate::config::{FAREWELLS, HUMAN_NAMES, HUMANS, Level, Opens, PostsDef, building};
use crate::entities::work;
use crate::jobs::in_a_shop;
use crate::sprints::{is_open, opens_when};
use crate::types::{GameState, Layer, MachineEntity, Worker};
use crate::upgrades::extra_posts;
use crate::world::{EventLevel, World};

/// What somebody is called, for as long as they are with the company.
pub fn name_of(worker: u32) -> &'static str {
    HUMAN_NAMES[(worker as usize * 5) % HUMAN_NAMES.len()]
}

/// The posts of a building, with the room that research made.
pub fn posts_of(state: &GameState, m: &MachineEntity) -> Option<PostsDef> {
    let posts = building(m.ty).posts?;
    Some(PostsDef { count: posts.count + extra_posts(state, m.ty), ..posts })
}

/// How fast its people make a building work (1 where nobody is needed): they add up.
pub fn staff_speed(m: &MachineEntity) -> f64 {
    if building(m.ty).posts.is_none_or(|p| p.optional) { 1.0 } else { m.staff.iter().map(|s| s.level.def().speed).sum() }
}

/// Nothing happens in it until somebody is hired.
pub fn unstaffed(m: &MachineEntity) -> bool {
    building(m.ty).posts.is_some_and(|p| !p.optional) && m.staff.is_empty()
}

/// Somebody signs off what the agent in it does.
pub fn signed_off(m: &MachineEntity) -> bool {
    building(m.ty).posts.is_some_and(|p| p.optional) && !m.staff.is_empty()
}

/// Chance that whoever signs off catches a defect the agent made or missed: the faster the agent, the less they look.
pub fn catch_chance(m: &MachineEntity, agent_cycle_ticks: f64) -> f64 {
    let speed: f64 = m.staff.iter().map(|s| s.level.def().speed).sum();
    (agent_cycle_ticks * speed / HUMANS.approver_attention_ticks).min(1.0)
}

/// How much of a block made by `m` counts as human work.
pub fn human_share_of(m: &MachineEntity) -> f64 {
    work(m).human_share.unwrap_or(0.0) + if signed_off(m) { HUMANS.approver_share } else { 0.0 }
}

/// Count one code block into the moving average of human work.
pub fn record_work(state: &mut GameState, human_share: f64) {
    let prev = state.stats.human_work.unwrap_or(1.0);
    state.stats.human_work = Some(prev + (human_share - prev) * HUMANS.work_average);
}

/// How a level the agency doesn't offer yet opens, or None if it does.
pub fn level_hint(state: &GameState, level: Level) -> Option<String> {
    opens_when(state, Opens::Level(level))
}

/// Everybody the company has: in a post, with the id of the building, or without one.
pub fn everybody(state: &GameState) -> impl Iterator<Item = (&Worker, Option<u32>)> {
    let at_work = state.entities.values().filter_map(|e| e.as_machine()).flat_map(|m| m.staff.iter().map(move |s| (s, Some(m.id))));
    at_work.chain(state.bench.iter().map(|s| (s, None)))
}

/// Why `level` can't take a post in `m`, or None if it can.
pub fn refusal(state: &GameState, m: &MachineEntity, level: Level) -> Option<String> {
    let name = building(m.ty).name.to_lowercase();
    let Some(posts) = posts_of(state, m) else {
        return Some(format!("Nobody works in a {name}."));
    };
    if level < posts.from {
        return Some(format!("A {name} takes a {} or better.", posts.from.def().name.to_lowercase()));
    }
    (m.staff.len() >= posts.count).then(|| format!("Every post in this {name} is taken."))
}

fn building_at(w: &mut World, x: i32, y: i32) -> Option<u32> {
    let id = w.id_at(x, y, Layer::Building);
    id.filter(|&id| w.state.machine(id).is_some_and(|m| building(m.ty).posts.is_some()) && !in_a_shop(&w.state, x, y))
}

/// Hire somebody new for the building at (x, y).
pub fn hire(w: &mut World, x: i32, y: i32, level: Level) {
    let Some(id) = building_at(w, x, y) else {
        return w.warn("There is no post for anybody there.");
    };
    if let Some(why) = refusal(&w.state, w.state.machine(id).unwrap(), level) {
        return w.warn(why);
    }
    let word = level.def().name.to_lowercase();
    if !is_open(&w.state, Opens::Level(level)) {
        return w.warn(format!("Hire & Sons has no {word} for you yet. {}.", level_hint(&w.state, level).unwrap_or_default()));
    }
    if !pay(w, level.def().price, &format!("a {word}")) {
        return;
    }
    let worker = Worker { id: w.state.hired, level };
    w.state.hired += 1;
    let (name, place) = (name_of(worker.id), building(w.state.machine(id).unwrap().ty).name.to_lowercase());
    w.state.machine_mut(id).unwrap().staff.push(worker);
    w.emit(EventLevel::Info, format!("{name}, {word}, starts today in the {place}."));
}

/// Take somebody out of wherever they are.
fn take(w: &mut World, worker: u32) -> Option<Worker> {
    if let Some(i) = w.state.bench.iter().position(|s| s.id == worker) {
        return Some(w.state.bench.remove(i));
    }
    let at = everybody(&w.state).find(|(s, _)| s.id == worker)?.1?;
    let staff = &mut w.state.machine_mut(at)?.staff;
    let i = staff.iter().position(|s| s.id == worker)?;
    Some(staff.remove(i))
}

/// Move somebody the company has to a free post.
pub fn assign(w: &mut World, x: i32, y: i32, worker: u32) {
    let Some(id) = building_at(w, x, y) else {
        return w.warn("There is no post for anybody there.");
    };
    let Some((level, from)) = everybody(&w.state).find(|(s, _)| s.id == worker).map(|(s, at)| (s.level, at)) else {
        return w.warn("They don't work here any more.");
    };
    if from == Some(id) {
        return;
    }
    if let Some(why) = refusal(&w.state, w.state.machine(id).unwrap(), level) {
        return w.warn(why);
    }
    let who = take(w, worker).expect("just found");
    w.state.machine_mut(id).unwrap().staff.push(who);
}

/// Take somebody out of their post: they wait for another one.
pub fn relieve(w: &mut World, worker: u32) {
    if w.state.bench.iter().any(|s| s.id == worker) {
        return;
    }
    match take(w, worker) {
        Some(who) => w.state.bench.push(who),
        None => w.warn("They don't work here any more."),
    }
}

/// Say goodbye to somebody. Every farewell is another one.
pub fn let_go(w: &mut World, worker: u32) {
    if take(w, worker).is_none() {
        return w.warn("They don't work here any more.");
    }
    let gone = w.state.stats.laid_off.unwrap_or(0);
    w.state.stats.laid_off = Some(gone + 1);
    let line = FAREWELLS[gone as usize % FAREWELLS.len()];
    w.emit(EventLevel::Info, line.replace("{name}", name_of(worker)));
}

/// The building goes, or the job in it does: its people wait for another post.
pub fn free_all(state: &mut GameState, staff: Vec<Worker>) {
    state.bench.extend(staff);
}
