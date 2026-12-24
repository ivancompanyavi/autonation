//! The company around the factory: its valuation, its production history, a benchmark of each
//! funding round, and the narrator's remarks on how it is going. All of it reacts to what the rest
//! of the tick already did, so it runs last in stage 5 and changes nothing the machines read.

use indexmap::IndexMap;
use serde::Serialize;

use crate::cash::charges;
use crate::config::{
    AFTER_IPO, BENCHMARK, BENCHMARK_NARRATION, CASH, HISTORY, MAIN_MODELS, Narration, REMARKS, RIVALS, RemarkTrigger, RivalDef, TICKETS,
    TICKS_PER_MINUTE, TICKS_PER_SECOND, VALUATION, benchmark_points, building, milestone, model_order, product, remark_voice,
};
use crate::entities::is_agent;
use crate::tutorial::narrate_once;
use crate::upgrades::owns_upgrade;
use crate::types::{
    Benchmark, BestScore, CompanyState, GameState, History, ItemKind, Leaderboard, LineType, MachineType, RoundStart, Trial,
};
use crate::world::{EventLevel, World};

fn round_start(state: &GameState, energy: f64) -> RoundStart {
    let s = &state.stats;
    RoundStart {
        tick: state.tick,
        shipped: s.shipped,
        products: s.products.clone(),
        energy,
        code: s.produced.get("code").copied().unwrap_or(0),
        defective: s.defective_produced,
    }
}

/// A company with nothing shipped yet; for an old save, one that starts from where the save is.
pub fn new_company(state: &GameState) -> CompanyState {
    CompanyState {
        valuation: 0.0,
        cash: CASH.start,
        shipped_valued: state.stats.shipped,
        rounds_seen: state.milestones_reached.len(),
        models_seen: state.unlocked_models.len(),
        energy: 0.0,
        history: History {
            start: state.tick,
            every: HISTORY.sample_ticks,
            shipped: vec![],
            valuation: vec![],
        },
        round_start: round_start(state, 0.0),
        benchmarks: vec![],
        leaderboard: None,
    }
}

/// How much hype multiplies what a feature is worth right now. Counts the rounds and models the
/// company has already announced, so a feature shipped on the tick a round closes still sells at the old price.
pub fn hype_multiple(state: &GameState) -> f64 {
    let c = &state.company;
    VALUATION.base_multiple
        + VALUATION.per_round * c.rounds_seen as f64
        + VALUATION.per_model * (c.models_seen as f64 - 1.0).max(0.0)
}

/// $ one more shipped feature adds to the valuation right now.
pub fn feature_value(state: &GameState) -> f64 {
    VALUATION.per_feature * hype_multiple(state)
}

/// $ one more shipped product of `kind` adds to the valuation right now.
pub fn product_value(state: &GameState, kind: ItemKind) -> f64 {
    feature_value(state) * product(kind).map_or(0.0, |p| p.value)
}

/// A product shipped, worth its price or a share of it: it adds to the valuation, and brings in its share of that as revenue.
pub fn value_shipment(st: &mut GameState, kind: ItemKind, worth: f64) {
    let gain = product_value(st, kind) * worth;
    st.company.valuation += gain;
    if charges(st) {
        st.company.cash += gain * CASH.revenue_share;
    }
    st.company.shipped_valued += 1;
}

/// $ from one customer who renews, right now.
pub fn renewal_value(st: &GameState) -> f64 {
    feature_value(st) * CASH.revenue_share * TICKETS.renewal
}

/// Products of `kind` shipped since the round began. A pitch bought this tick opens the next round
/// at the end of it, so until then nothing counts towards that one.
pub fn shipped_this_round(st: &GameState, kind: ItemKind) -> u64 {
    if st.company.rounds_seen < st.milestones_reached.len() {
        return 0;
    }
    let of = |m: &IndexMap<String, u64>| m.get(kind.key()).copied().unwrap_or(0);
    of(&st.stats.products).saturating_sub(of(&st.company.round_start.products))
}

/// End of stage 5: react to new rounds (and bank the
/// raise) and models, sample history, remark.
pub fn update_company(w: &mut World) {
    // Power actually used this tick: what each network served, in MW, over one tick.
    for i in 0..w.nets[LineType::PowerLine as usize].len() {
        let n = &w.nets[LineType::PowerLine as usize][i];
        if n.machines.iter().any(|&id| w.state.machine(id).is_some_and(|m| building(m.ty).small)) {
            continue; // the shops of clients pay their own bills
        }
        let add = n.supply.min(n.demand) / TICKS_PER_SECOND as f64;
        w.state.company.energy += add;
    }

    let paying = charges(&w.state);
    let st = &mut w.state;

    while st.company.models_seen < st.unlocked_models.len() {
        st.company.models_seen += 1;
        st.company.valuation += VALUATION.model_bump;
    }

    while st.company.rounds_seen < st.milestones_reached.len() {
        let index = st.milestones_reached[st.company.rounds_seen];
        st.company.rounds_seen += 1;
        st.company.valuation *= VALUATION.round_bump;
        if paying {
            st.company.cash += st.company.valuation * CASH.raise_share;
        }
        let round = milestone(index)
            .map(|m| m.round.to_string())
            .unwrap_or_else(|| format!("Round {index}"));
        record_benchmark(st, round);
    }

    sample_history(st);
    run_benchmark(w);
    check_remarks(w);
}

fn record_benchmark(st: &mut GameState, round: String) {
    let now = round_start(st, st.company.energy);
    let c = &mut st.company;
    let from = &c.round_start;
    let seconds = (now.tick - from.tick) as f64 / TICKS_PER_SECOND as f64;
    let shipped = now.shipped as f64 - from.shipped as f64;
    let code = now.code as f64 - from.code as f64;
    c.benchmarks.push(Benchmark {
        round,
        seconds,
        features_per_minute: if seconds > 0.0 {
            (shipped * 60.0) / seconds
        } else {
            0.0
        },
        energy_per_feature: if shipped > 0.0 {
            (now.energy - from.energy) / shipped
        } else {
            0.0
        },
        defect_rate: if code > 0.0 {
            (now.defective as f64 - from.defective as f64) / code
        } else {
            0.0
        },
    });
    c.round_start = now;
}

/// After the IPO (on the campus): once a second, see which is the best model an agent runs at full speed. One
/// that beats the best so far has to keep it up for a while before its score counts.
fn run_benchmark(w: &mut World) {
    if !w.state.campus || !w.state.milestone_reached(AFTER_IPO.milestone) || w.state.tick % TICKS_PER_SECOND as u64 != 0 {
        return;
    }
    let mut board = w.state.company.leaderboard.take().unwrap_or_default();
    let best = board.bests.last().map_or(-1, |b| model_order(&b.model));
    let running = best_at_full_speed(w).filter(|m| model_order(m) > best);
    match (&mut board.trial, running) {
        (Some(t), Some(m)) if t.model == m => t.seconds += 1,
        (_, Some(m)) => board.trial = Some(Trial { model: m, seconds: 1 }),
        // a hiccup costs a second, not the trial
        (Some(t), None) if t.seconds > 1 => t.seconds -= 1,
        (_, None) => board.trial = None,
    }
    let tick = w.state.tick;
    if let Some(t) = board.trial.take_if(|t| t.seconds >= BENCHMARK.hold_seconds) {
        let points = points_of(&t.model);
        w.emit(EventLevel::Success, format!("Model {} scores {points:.2} on the benchmark: first place, and a personal best.", t.model));
        board.bests.push(BestScore { model: t.model, tick });
        board.answered = false;
        narrate_once(w, "benchmark", |w| w.narrate(BENCHMARK_NARRATION, EventLevel::Info));
    }
    let late = board.bests.last().is_some_and(|b| tick >= b.tick + BENCHMARK.rival_minutes * TICKS_PER_MINUTE as u64);
    if late && !board.answered {
        board.answered = true;
        if let Some(first) = standings(&board).into_iter().next().filter(|s| !s.ours) {
            w.emit(EventLevel::Info, format!("{} announces the smartest model ever created: {:.2} on the benchmark. It is not ours.", first.name, first.points));
        }
    }
    w.state.company.leaderboard = Some(board);
}

/// The newest model that a coder or a reviewer has at work with all the power and compute it asks for.
fn best_at_full_speed(w: &mut World) -> Option<String> {
    let layout = w.layout();
    let mut best: Option<String> = None;
    for &id in &layout.machines {
        let Some(model) = w.state.machine(id).filter(|m| !building(m.ty).small && m.stall_ticks.unwrap_or(0) < BENCHMARK.pause_ticks).and_then(|m| m.model.clone()) else { continue };
        if best.as_ref().is_none_or(|b| model_order(&model) > model_order(b)) && w.fed(id) >= 1.0 {
            best = Some(model);
        }
    }
    best
}

/// Points of one of our models on the benchmark.
pub fn points_of(model: &str) -> f64 {
    benchmark_points(model_order(model) as f64 + 1.0)
}

/// One line of the benchmark leaderboard.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Standing {
    pub name: String,
    pub points: f64,
    pub ours: bool,
}

/// Everybody's best score, the highest first. Rivals keep pace with us: they always have, they say.
pub fn standings(board: &Leaderboard) -> Vec<Standing> {
    let ours = board.bests.last();
    let pace = ours.map_or(MAIN_MODELS.len() as f64, |b| model_order(&b.model) as f64 + 1.0);
    let rival = |r: &RivalDef| Standing {
        name: r.name.to_string(),
        points: benchmark_points((pace + if board.answered { r.answers } else { r.ahead }).max(1.0)),
        ours: false,
    };
    let us = ours.map(|b| Standing { name: format!("Us, with model {}", b.model), points: points_of(&b.model), ours: true });
    let mut all: Vec<Standing> = RIVALS.iter().map(rival).chain(us).collect();
    all.sort_by(|a, b| b.points.total_cmp(&a.points));
    all
}

/// Samples on whole intervals; a long game halves its resolution instead of growing the save.
fn sample_history(st: &mut GameState) {
    let shipped = st.stats.shipped;
    let valuation = st.company.valuation;
    let h = &mut st.company.history;
    let since = st.tick as i64 - h.start as i64;
    if since % h.every as i64 != 0 {
        return;
    }
    // A sample for this tick may exist already (e.g. two calls in one tick); never record it twice.
    if h.shipped.len() as i64 > since / h.every as i64 {
        return;
    }
    h.shipped.push(shipped);
    h.valuation.push(valuation);
    if h.shipped.len() > HISTORY.max_samples {
        h.shipped = h.shipped.iter().step_by(2).copied().collect();
        h.valuation = h.valuation.iter().step_by(2).copied().collect();
        h.every *= 2;
    }
}

fn measure(w: &mut World, t: &RemarkTrigger) -> f64 {
    let st = &w.state;
    match t {
        RemarkTrigger::Valuation { .. } => st.company.valuation,
        RemarkTrigger::Shipped { .. } => st.stats.shipped as f64,
        RemarkTrigger::Trashed { .. } => st.stats.trashed as f64,
        RemarkTrigger::Agents { .. } => count_machines(w, |ty| is_agent(ty.into()) && !building(ty).small),
        RemarkTrigger::Built { building, .. } => count_machines(w, |ty| ty == *building),
        RemarkTrigger::Product { product, .. } => st.stats.products_of(*product) as f64,
        RemarkTrigger::Area { area } => owns_upgrade(st, area) as u32 as f64,
        RemarkTrigger::Layoffs { .. } => st.stats.laid_off.unwrap_or(0) as f64,
        RemarkTrigger::Minutes { round, .. } if st.company.rounds_seen == *round => {
            (st.tick - st.company.round_start.tick) as f64 / TICKS_PER_MINUTE as f64
        }
        RemarkTrigger::Minutes { .. } => 0.0,
    }
}

fn count_machines(w: &mut World, of: impl Fn(MachineType) -> bool) -> f64 {
    let layout = w.layout();
    layout.machines.iter().filter(|id| of(w.state.machine(**id).unwrap().ty)).count() as f64
}

/// One-off remarks in the narrator's current voice. During onboarding only the ones about time passing.
fn check_remarks(w: &mut World) {
    let onboarding = !w.state.tutorial.done;
    let voice = remark_voice(w.state.milestones_reached.len());
    for r in REMARKS {
        if onboarding && !matches!(r.trigger, RemarkTrigger::Minutes { .. }) {
            continue;
        }
        if w.state.tutorial.narrated.iter().any(|n| n.strip_prefix("remark:") == Some(r.id)) {
            continue;
        }
        if measure(w, &r.trigger) >= r.trigger.at_least() {
            narrate_once(w, &format!("remark:{}", r.id), |w| {
                w.narrate(
                    Narration {
                        voice,
                        text: r.text,
                    },
                    EventLevel::Info,
                )
            });
        }
    }
}
