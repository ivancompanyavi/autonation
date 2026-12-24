//! The Research view's shop: upgrades bought once with cash or research points, and each funding round's pitch,
//! which closes the round. Model training is a separate track (`start_training`).

use serde::Serialize;

use crate::cash::{money, pay};
use crate::company::shipped_this_round;
use crate::config::{
    ConnectionType, MILESTONES, Opens, MilestoneDef, UPGRADES, UpgradeDef, UpgradeEffect, milestone,
    tiers_of, upgrade_def,
};
use crate::entities::{item_words, words_inside};
use crate::jobs::perk_speed;
use crate::research::{known, subject};
use crate::sprints::opens_when;
use crate::types::{GameState, ItemKind, MachineType};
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

/// Whether an upgrade for `building` also works on `ty`: a GPU hall is a bigger server.
fn counts_as(ty: MachineType, building: MachineType) -> bool {
    ty == building || crate::config::building(ty).upgrades_as == Some(building)
}

/// How much faster bought upgrades make every building of `ty` (1 = no boost).
pub fn upgrade_speed(state: &GameState, ty: MachineType) -> f64 {
    let mut factor = perk_speed(state, ty);
    for u in owned(state) {
        if let UpgradeEffect::Speed {
            building,
            factor: f,
        } = u.effect
        {
            if counts_as(ty, building) {
                factor *= f;
            }
        }
    }
    factor
}

/// How much more bought upgrades make every generator or server of `ty` supply (1 = no boost).
pub fn upgrade_supply(state: &GameState, ty: MachineType) -> f64 {
    let mut factor = 1.0;
    for u in owned(state) {
        if let UpgradeEffect::Supply {
            building,
            factor: f,
        } = u.effect
        {
            if counts_as(ty, building) {
                factor *= f;
            }
        }
    }
    factor
}

/// Whether belts or lines of `tier` can be laid: tier 0 always; a higher tier once an upgrade that
/// opens it (or a higher one) is bought. A sandbox has every tier, like every other unlock.
pub fn tier_open(state: &GameState, ty: ConnectionType, tier: usize) -> bool {
    if tier == 0 {
        return true;
    }
    if tier >= tiers_of(ty).len() {
        return false;
    }
    if !state.campaign {
        return true;
    }
    owned(state).any(
        |u| matches!(u.effect, UpgradeEffect::Tier { line, tier: t } if line == ty && t >= tier),
    )
}

/// The fastest open tier of belts or lines: what the build tool lays and the Upgrade tool raises to.
pub fn best_tier(state: &GameState, ty: ConnectionType) -> usize {
    let mut t = 0;
    while tier_open(state, ty, t + 1) {
        t += 1;
    }
    t
}

/// How many times over bought upgrades change something: 1 with none.
fn product_of(state: &GameState, factor: impl Fn(UpgradeEffect) -> Option<f64>) -> f64 {
    owned(state).filter_map(|u| factor(u.effect)).product()
}

/// How often an office still writes a bug.
pub fn bug_factor(state: &GameState) -> f64 {
    product_of(state, |e| if let UpgradeEffect::Bugs { factor } = e { Some(factor) } else { None })
}

/// How often a client is still misread.
pub fn misread_factor(state: &GameState) -> f64 {
    product_of(state, |e| if let UpgradeEffect::Misread { factor } = e { Some(factor) } else { None })
}

/// How many tickets a delivery still brings.
pub fn ticket_factor(state: &GameState) -> f64 {
    product_of(state, |e| if let UpgradeEffect::Tickets { factor } = e { Some(factor) } else { None })
}

/// How many docs a verbose model still writes.
pub fn docs_factor(state: &GameState) -> f64 {
    product_of(state, |e| if let UpgradeEffect::Docs { factor } = e { Some(factor) } else { None })
}

/// Posts that research has added to every building of `ty`.
pub fn extra_posts(state: &GameState, ty: MachineType) -> usize {
    let extra = |u: &UpgradeDef| match u.effect {
        UpgradeEffect::Posts { building, extra } if building == ty => extra,
        _ => 0,
    };
    owned(state).map(extra).sum()
}

/// Whether this game has any use for `u`: only a campus sells areas.
pub fn upgrade_offered(state: &GameState, u: &UpgradeDef) -> bool {
    state.campus || !matches!(u.effect, UpgradeEffect::Area { .. })
}

/// Whether `u` can be bought now: its round is open, its subject is known and it is not owned yet.
pub fn upgrade_available(state: &GameState, u: &UpgradeDef) -> bool {
    (u.requires_milestone == 0 || state.milestone_reached(u.requires_milestone))
        && u.research.is_none_or(|r| known(state, r.about))
        && !owns_upgrade(state, u.id)
}

pub fn buy_upgrade(w: &mut World, id: &str) {
    let Some(u) = upgrade_def(id).filter(|u| upgrade_offered(&w.state, u)) else {
        return w.warn(format!("Unknown upgrade {id}."));
    };
    if owns_upgrade(&w.state, id) {
        return w.warn(format!("{} is already bought.", u.name));
    }
    if let Some(s) = u.research.filter(|r| !known(&w.state, r.about)).map(|r| subject(r.about)) {
        return w.warn(format!("{} belongs to a subject nobody here knows yet: {}. It opens with {}.", u.name, s.name.to_lowercase(), s.when));
    }
    if !upgrade_available(&w.state, u) {
        return w.warn(format!(
            "{} opens with the {} round.",
            u.name,
            round_name(u.requires_milestone)
        ));
    }
    if let Some(r) = u.research.filter(|_| w.state.campaign) {
        if w.state.points < r.points {
            return w.warn(format!("Not enough research for {}: it takes {} points and you have {}.", u.name, r.points, w.state.points));
        }
        w.state.points -= r.points;
    }
    if !pay(w, u.price, u.name) {
        return;
    }
    w.state.upgrades.push(id.to_string());
    w.invalidate();
    let how = match u.research {
        _ if !w.state.campaign => "bought".to_string(),
        Some(r) => format!("researched for {} points", r.points),
        None => format!("bought for {}", money(u.price)),
    };
    w.emit(EventLevel::Success, format!("{} {how}: {}", u.name, u.summary));
}

/// The next funding round's pitch, or None once every round is closed.
pub fn next_pitch(state: &GameState) -> Option<&'static MilestoneDef> {
    MILESTONES
        .iter()
        .find(|m| !state.milestone_reached(m.index))
}

/// Whether the pitch's model requirement is met.
pub fn pitch_model_ready(state: &GameState, m: &MilestoneDef) -> bool {
    m.requires_model
        .is_none_or(|model| state.model_unlocked(model))
}

/// How far along the products a pitch asks for are.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ProductProgress {
    pub kind: ItemKind,
    /// "AI features"
    pub name: &'static str,
    pub count: u64,
    /// shipped since the round began, never more than `count`
    pub shipped: u64,
    pub ready: bool,
}

/// What the pitch still wants shipped, or None if it asks for no product. Only campaign games ask.
pub fn pitch_product(state: &GameState, m: &MilestoneDef) -> Option<ProductProgress> {
    let goal = m.requires_product.filter(|_| state.campaign)?;
    let shipped = shipped_this_round(state, goal.kind);
    Some(ProductProgress {
        kind: goal.kind,
        name: item_words(goal.kind),
        count: goal.count,
        shipped: shipped.min(goal.count),
        ready: shipped >= goal.count,
    })
}

/// Buy the next round's pitch: it closes the round and unlocks what the round lists.
pub fn buy_pitch(w: &mut World) {
    let Some(m) = next_pitch(&w.state) else {
        return w.warn("Every funding round is closed.");
    };
    if let Some(hint) = opens_when(&w.state, Opens::Pitch) {
        return w.warn(format!("The investors don't want to hear {} yet. {hint}.", m.name));
    }
    if !pitch_model_ready(&w.state, m) {
        return w.warn(format!(
            "{}: train model {} first.",
            m.name,
            m.requires_model.unwrap_or("")
        ));
    }
    if let Some(p) = pitch_product(&w.state, m).filter(|p| !p.ready) {
        return w.warn(format!(
            "{}: ship {} {} during this round first, {} so far.",
            m.name,
            p.count,
            words_inside(p.kind),
            p.shipped
        ));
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
    let unlocks = if m.unlocks.is_empty() {
        String::new()
    } else {
        format!(" Unlocked: {}.", m.unlocks.join(", "))
    };
    w.emit(
        EventLevel::Success,
        format!("{} round closed: {}.{unlocks}", m.round, m.name),
    );
    if let Some(n) = m.narration {
        w.narrate(n, EventLevel::Info);
    }
}

fn round_name(index: u32) -> String {
    milestone(index)
        .map(|m| m.round.to_string())
        .unwrap_or_else(|| format!("milestone {index}"))
}
