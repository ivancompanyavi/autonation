//! Jobs for the shops of Runway Row (Design doc: "Shop automation puzzles"). A shop asks when the round that
//! hurts its trade closes; saying yes opens its back room, a small place on the map with things of its own in
//! it. The client's budget pays for what is built there, never the company's cash. The out tray counts what
//! the line delivers, and when it does what the brief asks for long enough, the next step comes, and at the
//! end the owner signs. The shops and their numbers are the JOBS table.
//!
//! Jobs are optional and nothing in one can be lost: the budget comes back with every machine taken away.

use serde::Serialize;

use crate::cash::{charges, money};
use crate::config::{
    Check, FORGER, JOB_RULES, JOBS, JobDef, JobStep, MODELS, TICKS_PER_MINUTE, building, job, milestone, model_order,
};
use crate::grid::js_round;
use crate::inspect::rate;
use crate::rng::next_random;
use crate::types::{
    Delivered, Entity, GameState, Item, ItemKind, JobState, MachineEntity, MachineType, Medal, Person, Verdict,
};
use crate::world::{EventLevel, World};

/// The shop whose back room has the cell (x, y).
pub fn job_at(x: i32, y: i32) -> Option<&'static JobDef> {
    JOBS.iter().find(|j| j.room.contains(x, y))
}

/// Whether (x, y) is in a back room. An open map has none.
pub fn in_a_shop(state: &GameState, x: i32, y: i32) -> bool {
    state.campus && job_at(x, y).is_some()
}

pub fn job_state<'a>(state: &'a GameState, id: &str) -> Option<&'a JobState> {
    state.jobs.iter().find(|j| j.id == id)
}

/// Where the company is with a shop.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum JobStage {
    /// the shop still does well enough by itself
    Closed,
    /// the owner has a question
    Offered,
    Underway,
    /// the line does all that was asked: the owner can sign
    Ready,
    /// signed; the line can still get better
    Done,
}

pub fn job_stage(state: &GameState, def: &JobDef) -> JobStage {
    match job_state(state, def.id) {
        Some(j) if j.signed => JobStage::Done,
        Some(j) if j.step >= def.steps.len() => JobStage::Ready,
        Some(_) => JobStage::Underway,
        None if state.campus && (!state.campaign || state.milestone_reached(def.requires_milestone)) => JobStage::Offered,
        None => JobStage::Closed,
    }
}

/// The desk-sized machines of the shops that said they need us.
pub fn small_types(state: &GameState) -> Vec<MachineType> {
    let mut all = vec![];
    for def in state.jobs.iter().filter_map(|j| job(&j.id)) {
        all.extend(def.machines.iter().filter(|m| !all.contains(*m)).copied().collect::<Vec<_>>());
    }
    all
}

/// Say yes: the back room opens, with what belongs in it.
pub fn take_job(w: &mut World, id: &str) {
    let Some(def) = job(id) else {
        return w.warn(format!("Unknown job {id}."));
    };
    match job_stage(&w.state, def) {
        JobStage::Offered => {}
        JobStage::Closed => {
            let round = milestone(def.requires_milestone).map_or("next", |m| m.round);
            return w.warn(format!("{} manages without us until the {round} round closes.", def.shop));
        }
        _ => return w.warn(format!("{} is a client already.", def.shop)),
    }
    w.state.jobs.push(JobState { id: id.into(), step: 0, held: 0, delivered: vec![], signed: false, medal: None });
    for f in def.fixtures {
        let id = w.state.next_id;
        w.state.next_id += 1;
        let m = MachineEntity::new(id, f.ty, def.room.x + f.x, def.room.row() + f.y, f.dir, None);
        w.state.entities.insert(id, Entity::Machine(m));
    }
    w.invalidate();
    w.emit(EventLevel::Success, format!("{} is a client. The back room is open, and {} of theirs is yours to spend in it.", def.shop, money(def.budget)));
}

/// The owner signs: from now on the shop runs by itself.
pub fn hand_over(w: &mut World, id: &str) {
    let Some(def) = job(id) else {
        return w.warn(format!("Unknown job {id}."));
    };
    match job_stage(&w.state, def) {
        JobStage::Ready => {}
        JobStage::Done => return w.warn(format!("{} has signed already.", def.shop)),
        _ => return w.warn(format!("{} signs when the line does all that was asked.", def.owner)),
    }
    let j = w.state.jobs.iter_mut().find(|j| j.id == id).expect("it is ready");
    j.signed = true;
    j.medal = j.medal.max(Some(Medal::Bronze));
    let income = income_of(&w.state, def);
    w.emit(EventLevel::Success, format!("{} runs by itself now: {} a minute for the company. {}: {}", def.shop, money(income), def.perk.name, def.perk.summary));
}

/// Take everything out of a back room that didn't come with it. The budget is whole again.
pub fn clear_room(w: &mut World, id: &str) {
    let Some(def) = job(id) else {
        return w.warn(format!("Unknown job {id}."));
    };
    let ours: Vec<u32> = built(&w.state, def).map(Entity::id).collect();
    for id in ours {
        w.state.entities.remove(&id);
    }
    room_changed(w, def.room.x, def.room.row());
    w.invalidate();
}

/// What the player built in a back room.
fn built<'a>(state: &'a GameState, def: &'a JobDef) -> impl Iterator<Item = &'a Entity> {
    state.entities.values().filter(|e| def.room.contains(e.x(), e.y()) && !is_fixture(e))
}

/// It came with a room: nobody moves or removes it.
pub fn is_fixture(e: &Entity) -> bool {
    e.as_machine().is_some_and(|m| building(m.ty).fixture)
}

/// $ of the budget that stands in the room.
pub fn spent(state: &GameState, def: &JobDef) -> f64 {
    built(state, def).filter_map(Entity::paid).sum()
}

/// Cells of the floor it takes. Lines run overhead.
pub fn cells_used(state: &GameState, def: &JobDef) -> usize {
    built(state, def).filter(|e| !e.ty().is_line()).count()
}

/// Why the client's budget can't pay `price` more, if it can't.
pub fn over_budget(state: &GameState, def: &JobDef, price: f64) -> Option<String> {
    let left = def.budget - spent(state, def);
    (price > left).then(|| format!("Over the client's budget: it costs {} and {} of it is left", money(price), money(left)))
}

/// How much faster signed shops make every building of `ty` (1 = no boost).
pub fn perk_speed(state: &GameState, ty: MachineType) -> f64 {
    state.jobs.iter().filter(|j| j.signed).filter_map(|j| job(&j.id)).filter(|d| d.perk.building == ty).map(|d| d.perk.speed).product()
}

fn income_of(state: &GameState, def: &JobDef) -> f64 {
    let medal = job_state(state, def.id).and_then(|j| j.medal);
    def.income
        * match medal {
            Some(Medal::Gold) => JOB_RULES.gold_income,
            Some(Medal::Silver) => JOB_RULES.silver_income,
            _ => 1.0,
        }
}

// ------------------------------------------------------------------ people on paper

/// The model that writes the fabricated applications now: the newest one there is.
pub fn forger(w: &World) -> String {
    let newest = w.newest_model();
    if model_order(&newest) < model_order(FORGER) { FORGER.to_string() } else { newest }
}

/// The next application out of an in tray: it deals from a shuffled hand and shuffles again when that is empty.
pub fn next_application(w: &mut World, m: &mut MachineEntity) -> Item {
    let def = job_at(m.x, m.y).expect("in trays stand in shops");
    if m.deck.is_empty() {
        let mut pick = |n: usize| (next_random(&mut w.state) * n as f64) as usize;
        let hand = def.hand;
        let kinds = [(hand.ordinary, false, false, 1), (hand.unusual, true, false, def.unusual.len()), (hand.fabricated, false, true, def.fabricated.len())];
        for (n, unusual, fabricated, lines) in kinds {
            for _ in 0..n {
                m.deck.push(Person { fabricated, unusual, line: pick(lines), verdict: None });
            }
        }
        for i in (1..m.deck.len()).rev() {
            m.deck.swap(i, pick(i + 1));
        }
    }
    let person = m.deck.pop().expect("a hand has people in it");
    let mut item = w.new_item(ItemKind::Application);
    item.model = person.fabricated.then(|| forger(w));
    item.person = Some(person);
    item
}

/// Check one application: it goes on, or leaves by the reject port with what the check said about it.
pub fn check(w: &mut World, m: &mut MachineEntity, how: Check, mut item: Item) -> Vec<Item> {
    let author = item.model.clone();
    let Some(p) = item.person.as_mut() else { return vec![item] };
    let (passes, verdict) = match how {
        // a model finds nothing wrong with its own writing, and then it trusts everybody
        Check::Read if m.model.as_deref().is_some_and(|own| blind(w, own)) && author.is_none_or(|a| Some(a) == m.model) => (true, Verdict::Liked),
        Check::Read if p.fabricated || p.unusual => (false, Verdict::Doubted),
        Check::Read => (true, Verdict::Liked),
        Check::Call if p.fabricated => (false, Verdict::Unknown),
        Check::Call => (true, Verdict::Confirmed),
    };
    p.verdict = Some(verdict);
    if verdict != Verdict::Liked {
        m.last_seen = Some(p.clone());
    }
    if passes {
        return vec![item];
    }
    m.rejects.push(item);
    vec![]
}

/// Whether a screening bot on `model` reads what that same model writes.
fn blind(w: &World, model: &str) -> bool {
    forger(w) == model
}

/// A matching desk puts a person and a job together.
pub fn place_person(w: &mut World, consumed: &[Item]) -> Vec<Item> {
    let mut item = w.new_item(ItemKind::Placement);
    if let Some(a) = consumed.iter().find(|i| i.kind == ItemKind::Application) {
        item.model = a.model.clone();
        item.person = a.person.clone();
    }
    vec![item]
}

/// Something reaches an out tray.
pub fn deliver(w: &mut World, tray: &MachineEntity, item: &Item) {
    let tick = w.state.tick;
    let id = job_at(tray.x, tray.y).map_or("", |d| d.id);
    if let Some(j) = w.state.jobs.iter_mut().find(|j| j.id == id) {
        j.delivered.push(Delivered { tick, bad: item.person.as_ref().is_some_and(|p| p.fabricated) });
    }
}

// ------------------------------------------------------------------ the meter

/// What the out tray says about the last minutes: deliveries a minute, and the share of them that was bad.
fn measure(j: &JobState) -> (f64, f64) {
    let n = j.delivered.len() as f64;
    let bad = j.delivered.iter().filter(|d| d.bad).count() as f64;
    let minutes = JOB_RULES.window_ticks as f64 / TICKS_PER_MINUTE as f64;
    (n / minutes, if n > 0.0 { bad / n } else { 0.0 })
}

/// The step the line is held to: past the last one, still the last one.
fn step_of(def: &JobDef, j: &JobState) -> &'static JobStep {
    &def.steps[j.step.min(def.steps.len() - 1)]
}

fn meets(j: &JobState, step: &JobStep) -> bool {
    let (rate, bad) = measure(j);
    rate >= step.rate && bad <= step.bad
}

/// What the line would earn if it kept the target up as it stands.
fn medal_now(state: &GameState, def: &JobDef) -> Medal {
    if spent(state, def) > def.budget * (1.0 - JOB_RULES.silver_unspent) {
        Medal::Bronze
    } else if cells_used(state, def) > def.gold_cells {
        Medal::Silver
    } else {
        Medal::Gold
    }
}

/// End of the tick: read the meters, move the briefs on, and collect what signed shops pay.
pub fn update_jobs(w: &mut World) {
    let now = w.state.tick;
    for i in 0..w.state.jobs.len() {
        let Some(def) = job(&w.state.jobs[i].id) else { continue };
        if w.state.jobs[i].signed && charges(&w.state) {
            w.state.company.cash += income_of(&w.state, def) / TICKS_PER_MINUTE as f64;
        }
        let j = &mut w.state.jobs[i];
        j.delivered.retain(|d| d.tick + JOB_RULES.window_ticks as u64 > now);
        let step = step_of(def, j);
        if !meets(j, step) {
            // a hiccup costs what it lasts, not all of it
            j.held = j.held.saturating_sub(1);
            continue;
        }
        j.held = (j.held + 1).min(JOB_RULES.hold_ticks);
        if j.held < JOB_RULES.hold_ticks {
            continue;
        }
        if j.step < def.steps.len() {
            j.step += 1;
            let last = j.step == def.steps.len();
            if !last {
                j.held = 0;
            }
            w.emit(EventLevel::Success, format!("{}: \"{}\" is done. {}", def.shop, step.name, step.done));
            if last {
                w.emit(EventLevel::Info, format!("{} is ready to sign. Talk to {}.", def.shop, def.owner));
            }
        }
        if w.state.jobs[i].step == def.steps.len() {
            let medal = Some(medal_now(&w.state, def));
            let j = &mut w.state.jobs[i];
            if medal > j.medal {
                let better = j.medal.is_some();
                j.medal = medal;
                if better {
                    w.emit(EventLevel::Success, format!("{}: the line earns {} now.", def.shop, medal_words(medal.unwrap())));
                }
            }
        }
    }
}

/// Something was built or taken away at (x, y): from there on a finished line is measured afresh, so that a
/// medal is for one line and not for the remains of another.
pub fn room_changed(w: &mut World, x: i32, y: i32) {
    let Some(def) = job_at(x, y) else { return };
    if let Some(j) = w.state.jobs.iter_mut().find(|j| j.id == def.id && j.step >= def.steps.len()) {
        j.held = 0;
        j.delivered.clear();
    }
}

pub fn medal_words(m: Medal) -> &'static str {
    match m {
        Medal::Bronze => "bronze",
        Medal::Silver => "silver",
        Medal::Gold => "gold",
    }
}

// ------------------------------------------------------------------ views

/// A shop's brief and how the line does, for its meter, its owner and the player's card.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobView {
    pub id: &'static str,
    pub shop: &'static str,
    pub owner: &'static str,
    pub stage: JobStage,
    /// from 0; `steps` when every one is done
    pub step: usize,
    pub steps: usize,
    pub name: &'static str,
    /// the target, in words: "8 placements a minute, at most 1 bad in 20"
    pub asks: String,
    pub why: &'static str,
    /// what the line does, in words: "6 placements a minute, 1 bad in 4"
    pub does: String,
    /// deliveries a minute over the last two, and what is asked
    pub rate: f64,
    pub rate_asked: f64,
    pub enough: bool,
    /// share of them that is bad, and what is allowed
    pub bad: f64,
    pub bad_allowed: f64,
    pub clean: bool,
    /// how much of the time it has to hold it has held, 0..1
    pub held: f64,
    /// what the out tray counted lately, oldest first: true for a bad one
    pub recent: Vec<bool>,
    pub budget: f64,
    pub spent: f64,
    pub cells: usize,
    pub medal: Option<Medal>,
    /// how the line gets a better one, if there is one
    pub next_medal: Option<String>,
    /// $ a minute, once signed
    pub income: f64,
}

fn a_minute(def: &JobDef, n: f64) -> String {
    format!("{} {} a minute", rate(n), def.delivers[(rate(n) != "1") as usize])
}

/// "1 in 4 fabricated", "none fabricated".
fn bad_words(def: &JobDef, share: f64) -> String {
    if share <= 0.0 { format!("none {}", def.bad) } else { format!("1 in {} {}", js_round(1.0 / share), def.bad) }
}

pub fn job_view(w: &World, id: &str) -> Option<JobView> {
    let def = job(id)?;
    let stage = job_stage(&w.state, def);
    let new = JobState { id: id.into(), step: 0, held: 0, delivered: vec![], signed: false, medal: None };
    let j = job_state(&w.state, id).unwrap_or(&new);
    let step = step_of(def, j);
    let (now, bad) = measure(j);
    let (spent, cells) = (spent(&w.state, def), cells_used(&w.state, def));
    let least = def.budget * (1.0 - JOB_RULES.silver_unspent);
    let next_medal = match j.medal {
        None | Some(Medal::Bronze) => Some(format!("Silver: a line that costs {} or less", money(least.floor()))),
        Some(Medal::Silver) => Some(format!("Gold: that, on {} cells or fewer", def.gold_cells)),
        Some(Medal::Gold) => None,
    };
    Some(JobView {
        id: def.id,
        shop: def.shop,
        owner: def.owner,
        stage,
        step: j.step,
        steps: def.steps.len(),
        name: step.name,
        asks: if step.bad >= 1.0 { a_minute(def, step.rate) } else { format!("{}, at most {}", a_minute(def, step.rate), bad_words(def, step.bad)) },
        why: step.why,
        does: if now > 0.0 { format!("{}, {}", a_minute(def, now), bad_words(def, bad)) } else { "Nothing has arrived yet".into() },
        rate: now,
        rate_asked: step.rate,
        enough: now >= step.rate,
        bad,
        bad_allowed: step.bad,
        clean: bad <= step.bad,
        held: j.held as f64 / JOB_RULES.hold_ticks as f64,
        recent: j.delivered.iter().map(|d| d.bad).collect(),
        budget: def.budget,
        spent,
        cells,
        medal: j.medal,
        next_medal: next_medal.filter(|_| stage == JobStage::Ready || stage == JobStage::Done),
        income: income_of(&w.state, def),
    })
}

/// What a check in a shop makes of people, in words.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckView {
    /// how it tells honest from fabricated, as it is set up now
    pub how: String,
    /// it can't see what it is there to find
    pub blind: bool,
    /// the last person it stopped or cleared, and what about them
    pub last: Option<String>,
}

pub fn check_view(w: &World, id: u32) -> Option<CheckView> {
    let m = w.state.machine(id)?;
    let how = building(m.ty).checks?;
    let def = job_at(m.x, m.y)?;
    let author = forger(w);
    let own = m.model.as_deref().unwrap_or_default();
    let is_blind = how == Check::Read && blind(w, own);
    let text = match how {
        Check::Read if is_blind => format!("Model {own} also writes the fabricated applications, and finds them excellent. It passes everybody. An older model would doubt them."),
        Check::Read => format!("Model {author} writes the fabricated applications, and model {own} doubts every one. It also doubts honest people who are a little unusual."),
        Check::Call => "Somebody at their last job picks up, or nobody there has heard of them. It is never wrong.".into(),
    };
    Some(CheckView { how: text, blind: is_blind, last: m.last_seen.as_ref().and_then(|p| said_of(def, p)) })
}

/// A model that a check could read with.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaderView {
    pub model: &'static str,
    pub chosen: bool,
    /// it writes the fabricated applications itself, so it trusts everybody
    pub blind: bool,
}

/// The models a check that reads can run, oldest first. Empty for any other machine.
pub fn readers(w: &World, id: u32) -> Vec<ReaderView> {
    let Some(m) = w.state.machine(id).filter(|m| building(m.ty).checks == Some(Check::Read)) else { return vec![] };
    let ours = MODELS.iter().filter(|d| w.state.model_unlocked(d.id));
    ours.map(|d| ReaderView { model: d.id, chosen: m.model.as_deref() == Some(d.id), blind: blind(w, d.id) }).collect()
}

/// What a check said about one person, in words. None while nobody has checked them, or nothing stood out.
pub fn said_of(def: &JobDef, p: &Person) -> Option<String> {
    let line = if p.fabricated { def.fabricated.get(p.line) } else { def.unusual.get(p.line).filter(|_| p.unusual) };
    match (p.verdict?, line) {
        (Verdict::Doubted, Some(line)) => Some(format!("Doubted: {line}")),
        (Verdict::Unknown, Some(line)) => Some(format!("Fabricated: {line}. Nobody has ever met them")),
        (Verdict::Confirmed, Some(line)) => Some(format!("A real person: {line}. Their old boss misses them")),
        (Verdict::Confirmed, None) => Some("A real person. Their old boss picked up".into()),
        _ => None,
    }
}
