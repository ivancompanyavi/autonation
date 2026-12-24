//! Stock options: every delivery fills a bar, a full bar is one more of them, and they buy the founder's gear (the
//! GEAR table). Campaign games only: a sandbox has all the gear.

use serde::Serialize;

use crate::config::{GEAR, GearDef, STOCK, milestone};
use crate::types::GameState;
use crate::world::{EventLevel, World};

/// Features' worth that the next stock option takes in all.
fn needed(earned: u32) -> f64 {
    STOCK.first + STOCK.more * earned as f64
}

/// Something was delivered, worth so many features.
pub fn vest(w: &mut World, worth: f64) {
    if !w.state.campaign {
        return;
    }
    let s = &mut w.state.stock;
    s.bar += worth;
    let before = s.earned;
    while s.bar >= needed(s.earned) {
        s.bar -= needed(s.earned);
        s.earned += 1;
    }
    let more = s.earned - before;
    if more > 0 {
        let what = if more == 1 { "A stock option has vested".to_string() } else { format!("{more} stock options have vested") };
        let left = options(&w.state);
        w.emit(EventLevel::Success, format!("{what}. You have {left}."));
    }
}

/// Stock options in hand.
pub fn options(state: &GameState) -> u32 {
    let spent: u32 = GEAR.iter().filter(|g| state.stock.gear.iter().any(|id| id == g.id)).map(|g| g.price).sum();
    state.stock.earned.saturating_sub(spent)
}

pub fn owns_gear(state: &GameState, id: &str) -> bool {
    !state.campaign || state.stock.gear.iter().any(|g| g == id)
}

fn offered(state: &GameState, g: &GearDef) -> bool {
    state.milestones_reached.len() >= g.round
}

/// Buy a piece of gear with stock options.
pub fn buy_gear(w: &mut World, id: &str) {
    let Some(g) = GEAR.iter().find(|g| g.id == id) else {
        return w.warn(format!("There is no {id} in the shop."));
    };
    if owns_gear(&w.state, id) {
        return w.warn(format!("{}: you have one already.", g.name));
    }
    if !offered(&w.state, g) {
        return w.warn(format!("{} opens with the {} round.", g.name, round_name(g)));
    }
    let have = options(&w.state);
    if have < g.price {
        return w.warn(format!("Not enough stock options: a {} takes {} and you have {have}.", g.name.to_lowercase(), g.price));
    }
    w.state.stock.gear.push(id.to_string());
    w.emit(EventLevel::Success, format!("{} is yours. {}", g.name, g.summary));
}

fn round_name(g: &GearDef) -> &'static str {
    milestone(g.round as u32).map_or("next", |m| m.round)
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GearView {
    pub id: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
    pub price: u32,
    pub owned: bool,
    pub affordable: bool,
    /// the round that opens it, while it is not in the shop yet
    pub opens_at: Option<&'static str>,
}

/// What the company shop shows.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StockView {
    pub options: u32,
    /// how full the bar of the next one is, in features' worth, and what it takes
    pub bar: f64,
    pub needed: f64,
    pub gear: Vec<GearView>,
}

/// The stock options and what they buy, or None in a sandbox.
pub fn stock_options_view(w: &World) -> Option<StockView> {
    let st = &w.state;
    let have = options(st);
    st.campaign.then(|| StockView {
        options: have,
        bar: st.stock.bar,
        needed: needed(st.stock.earned),
        gear: GEAR
            .iter()
            .map(|g| GearView {
                id: g.id,
                name: g.name,
                summary: g.summary,
                price: g.price,
                owned: owns_gear(st, g.id),
                affordable: have >= g.price,
                opens_at: (!offered(st, g)).then(|| round_name(g)),
            })
            .collect(),
    })
}
