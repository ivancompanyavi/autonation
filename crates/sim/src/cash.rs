//! Cash (Design doc: "Costs"): what buildings, automation, upgrades, pitches and training runs
//! cost, and what shipping and closing rounds bring in. Only campaign games charge.

use crate::config::{ConnectionType, building, connection, research, tiers_of};
use crate::entities::entity_name;
use crate::grid::js_round;
use crate::types::{EntityType, GameState};
use crate::world::World;

/// Whether this game charges for things: campaign games do, sandboxes don't.
pub fn charges(state: &GameState) -> bool {
    state.campaign
}

/// $ to build one of `ty` (one cell, for belts and lines, at `tier`).
pub fn price_of(ty: EntityType, tier: usize) -> f64 {
    match ty {
        EntityType::Machine(m) => {
            let grade = building(m).link.as_ref().and_then(|l| l.tiers.get(tier));
            building(m).price * grade.map_or(1.0, |t| t.price_factor)
        }
        other => {
            let factor = ConnectionType::of(other)
                .and_then(|c| tiers_of(c).get(tier))
                .map_or(1.0, |t| t.price_factor);
            connection(other).map(|c| c.price).unwrap_or(0.0) * factor
        }
    }
}

/// $ to start a training run.
pub fn research_price(id: &str) -> f64 {
    research(id).map(|r| r.price).unwrap_or(0.0)
}

/// "$12,345", for messages.
pub fn money(n: f64) -> String {
    let r = js_round(n);
    let neg = r < 0.0;
    let digits = format!("{}", r.abs() as u64);
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("${}{}", if neg { "-" } else { "" }, out)
}

/// Take `amount` from the bank for `what`. Refuses (with a warning) rather than going below zero.
pub fn pay(w: &mut World, amount: f64, what: &str) -> bool {
    if !charges(&w.state) || amount <= 0.0 {
        return true;
    }
    let cash = w.state.company.cash;
    if cash < amount {
        w.warn(format!(
            "Not enough cash for {what}: it costs {} and you have {}.",
            money(amount),
            money(cash)
        ));
        return false;
    }
    w.state.company.cash -= amount;
    true
}

/// Pay for building `ty` and return what the entity should remember as paid (0 in a sandbox).
pub fn pay_to_build(w: &mut World, ty: EntityType, tier: usize) -> Option<f64> {
    let price = price_of(ty, tier);
    if !pay(w, price, &format!("a {}", entity_name(ty).to_lowercase())) {
        return None;
    }
    Some(if charges(&w.state) { price } else { 0.0 })
}

/// Put money back in the bank (a refund).
pub fn refund(w: &mut World, amount: f64) {
    if charges(&w.state) && amount > 0.0 {
        w.state.company.cash += amount;
    }
}
