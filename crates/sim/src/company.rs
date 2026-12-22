//! The company around the factory: its valuation, its production history, a benchmark of each
//! funding round, and the narrator's remarks on how it is going. All of it reacts to what the rest
//! of the tick already did, so it runs last in stage 5 and changes nothing the machines read.

use indexmap::IndexMap;

use crate::cash::charges;
use crate::config::{
    CASH, HISTORY, Narration, REMARKS, RemarkTrigger, TICKS_PER_MINUTE, TICKS_PER_SECOND, VALUATION, milestone,
    product, remark_voice,
};
use crate::entities::is_agent;
use crate::tutorial::narrate_once;
use crate::upgrades::owns_upgrade;
use crate::types::{
    Benchmark, CompanyState, GameState, History, ItemKind, LineType, MachineType, RoundStart,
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

/// A product shipped: it adds to the valuation, and brings in its share of that as revenue.
pub fn value_shipment(st: &mut GameState, kind: ItemKind) {
    let gain = product_value(st, kind);
    st.company.valuation += gain;
    if charges(st) {
        st.company.cash += gain * CASH.revenue_share;
    }
    st.company.shipped_valued += 1;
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
        RemarkTrigger::Agents { .. } => count_machines(w, |ty| is_agent(ty.into())),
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
