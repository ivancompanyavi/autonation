//! Everything the HUD shows, as text: the top bar, the hotbar, what the crosshair points at, the
//! inspector, the tutorial card, the event log and the Research window. Numbers come from the
//! sim's views; this only words and lays them out.

use autonation_sim::cash::money;
use autonation_sim::config::BELT_TIERS;
use autonation_sim::entities::entity_name;
use autonation_sim::inspect::{
    StatusState, UpgradeStatus, active_tip, cash_view, company_view, current_round, describe_machine, dismantle_view, js_num, line_capacity,
    machine_status, rate, research_view, tutorial_view, workforce,
};
use autonation_sim::{Entity, EventLevel};

use crate::build_menu::{BuildMenu, build_menu};
use crate::game::{Command, Game, Panel, Start, View};
use crate::machine_panel::{MachinePanel, machine_panel};

#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    /// the key that picks it ("1"... "0"), if it has one
    pub key: String,
    pub name: String,
    /// "$5k", "free", or empty in a sandbox
    pub price: String,
    pub selected: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub label: String,
    pub detail: String,
    pub command: Command,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub title: String,
    pub buttons: Vec<Button>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Hud {
    pub top: String,
    pub hotbar: Vec<Slot>,
    /// under the crosshair
    pub target: String,
    /// the building aimed at: title and lines
    pub inspector: Option<(String, Vec<String>)>,
    /// onboarding step or a tip: title and text
    pub tutorial: Option<(String, String)>,
    /// recent events, newest last: (is a warning, text)
    pub log: Vec<(bool, String)>,
    pub help: String,
    pub notice: Option<String>,
    /// the Research window, when open
    pub research: Option<Vec<Section>>,
    /// the build menu, when open
    pub build_menu: Option<BuildMenu>,
    /// the panel of one machine, when open
    pub machine: Option<MachinePanel>,
    pub crosshair: bool,
}

fn secs(ticks: u64) -> String {
    let s = ticks / 20;
    format!("{}:{:02}", s / 60, s % 60)
}

pub(crate) fn pct(x: f64) -> String {
    format!("{}%", (x * 100.0).round())
}

pub fn hud(g: &mut Game, recording: bool) -> Hud {
    let mut h = Hud { crosshair: g.view == View::Walk && !recording, ..Hud::default() };
    top(g, &mut h);
    if recording {
        return h;
    }
    hotbar(g, &mut h);
    target(g, &mut h);
    tutorial(g, &mut h);
    h.log = g
        .log
        .iter()
        .rev()
        .take(5)
        .rev()
        .map(|e| (e.level == EventLevel::Warn, format!("[{}] {}", secs(e.tick), e.text)))
        .collect();
    h.notice = g.notice.as_ref().map(|(t, _)| t.clone());
    match g.panel {
        Some(Panel::Research) => h.research = Some(research(g)),
        Some(Panel::Build) => h.build_menu = Some(build_menu(g)),
        Some(Panel::Machine(id)) => h.machine = machine_panel(g, id),
        None => {}
    }
    h.help = if g.touch { touch_help(g) } else { key_help(g) };
    h
}

fn touch_help(g: &Game) -> String {
    match (g.view, g.panel) {
        (_, Some(_)) => "Tap a button  |  drag to scroll  |  Close".into(),
        (View::Walk, None) => "Left thumb: move  |  right: drag to look, tap to use\nBuild: tap, or hold and look to lay belts and lines\nMenu: everything you can build  Next / Prev: hotbar  Hand: empty hand  Map: from above".into(),
        (View::Overhead, None) => "Map: left thumb pans, drag up or down to zoom  |  Walk: back on foot".into(),
    }
}

fn key_help(g: &Game) -> String {
    match (g.view, g.panel) {
        // the menu says how to use it itself
        (_, Some(Panel::Build)) => String::new(),
        (_, Some(Panel::Machine(_))) => "Click a button  |  E or Esc closes".into(),
        (_, Some(Panel::Research)) => "Click a button  |  Tab or Esc closes".into(),
        (View::Walk, None) => "WASD walk  Shift run  Space jump  |  Q build menu  1-0 or wheel: hotbar  F dismantle  E open a machine\nleft click build (hold to lay belts and lines)  right click puts the tool away  R rotate  Z undo\nU upgrade  T automate  Y rehire  J clear jam  |  Tab research  P pause  - + speed  M map  K save  L load".into(),
        (View::Overhead, None) => "Map view: WASD pan  Q/E rotate  wheel zoom  |  M back on foot  Tab research".into(),
    }
}

fn top(g: &mut Game, h: &mut Hud) {
    let speed = if g.speed == 0 { "paused".to_string() } else { format!("{}x", g.speed) };
    let st_tick = g.sim.state().tick;
    let shipped = g.sim.state().stats.shipped;
    let models = g.sim.state().unlocked_models.join(", ");
    let w = g.sim.world();
    let company = company_view(w);
    let cash = cash_view(w);
    let round = current_round(w);
    let people = workforce(w);
    let mut parts = vec![
        format!("{} ({speed})", secs(st_tick)),
        format!("Valuation {}", money(company.valuation)),
    ];
    if let Some(c) = cash {
        parts.push(format!("Cash {}", money(c.cash)));
    }
    parts.push(format!("Round: {round}"));
    if let Some(next) = g.sim.milestone_progress() {
        let price = if next.price > 0.0 { format!(" {}", money(next.price)) } else { String::new() };
        parts.push(format!("Next pitch: {}{price}", next.name));
    }
    parts.push(format!("People {} ({} human)", people.developers, pct(people.human_work)));
    parts.push(format!("Models {models}"));
    parts.push(format!("Shipped {shipped}"));
    h.top = parts.join("   ");
}

fn hotbar(g: &mut Game, h: &mut Hud) {
    let slot = g.slot();
    let charges = autonation_sim::cash::charges(g.sim.state());
    let bar = g.hotbar();
    h.hotbar = bar
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let price = match s {
                Some(ty) if charges => {
                    let tier = g.lay_tier(*ty).unwrap_or(0);
                    money(autonation_sim::cash::price_of(*ty, tier))
                }
                _ => String::new(),
            };
            Slot {
                key: match i {
                    1..=9 => i.to_string(),
                    10 => "0".into(),
                    _ => String::new(),
                },
                name: s.map(entity_name).unwrap_or(if i == 0 { "Hand" } else { "" }).to_string(),
                price,
                // something in hand that is on no slot leaves the whole bar unselected
                selected: i == slot && *s == g.hand && !g.dismantling,
            }
        })
        .collect();
}

fn target(g: &mut Game, h: &mut Hud) {
    if g.view != View::Walk {
        return;
    }
    if let (Some(ty), Some(_)) = (g.hand, g.target.anchor) {
        let price = g.hand_price().map(|p| format!(" for {}", money(p))).unwrap_or_default();
        h.target = match &g.target.blocked {
            Some(why) => format!("Can't build a {} here. {why}", entity_name(ty)),
            None => format!("Click to build a {}{price}  (R rotates)", entity_name(ty)),
        };
    }
    if g.dismantling {
        h.target = dismantle_text(g);
    }
    // an open window says it all
    if g.panel.is_some() {
        h.target.clear();
        return;
    }
    let Some(id) = g.target.entity else { return };
    let Some(e) = g.sim.state().entities.get(&id).cloned() else { return };
    let name = entity_name(e.ty()).to_string();
    let mut lines = Vec::new();
    match &e {
        Entity::Belt(b) => {
            let t = &BELT_TIERS[b.tier];
            lines.push(format!("{}: {} items/s", t.name, js_num(t.capacity)));
            if let Some(item) = &b.item {
                lines.push(format!("Carrying: {:?}", item.kind));
            }
        }
        Entity::Line(l) => {
            let c = line_capacity(l);
            lines.push(format!("{}: {} {}", c.name, js_num(c.capacity), c.unit.key()));
        }
        Entity::Machine(m) => {
            let w = g.sim.world();
            if let Some(model) = &m.model {
                lines.push(format!("Model {model}"));
            }
            if let Some(s) = machine_status(w, id) {
                let state = match s.state {
                    StatusState::Live(_) => String::new(),
                    StatusState::Stall(r) => format!("[{}] ", r.key()),
                };
                lines.push(format!("{state}{}", s.message));
            }
            if let Some(v) = describe_machine(w, id) {
                lines.push(format!("Speed {}", pct(v.speed)));
                if let Some(p) = v.power {
                    let net = if p.connected { pct(p.ratio) } else { "not connected".into() };
                    lines.push(format!("Power {} MW, network {net}", js_num(p.demand)));
                }
                if let Some(c) = v.compute {
                    let net = if c.connected { pct(c.ratio) } else { "not connected".into() };
                    lines.push(format!("Compute {} tok/s, network {net}", js_num(c.demand)));
                }
                if let Some(b) = v.buffer {
                    lines.push(format!("Input {} / {}", b.count, js_num(b.capacity)));
                }
                if let Some(s) = v.supplies {
                    lines.push(format!("Supplies {} {}", rate(s.amount), s.unit.key()));
                }
                if let Some(f) = v.failure_rate {
                    lines.push(format!("Failure rate on the spec sheet {}", pct(f)));
                }
                if let Some(hu) = v.human {
                    let state = if hu.staffed { "at work" } else { "nobody here" };
                    lines.push(format!("{} ({}), {state}; {} waiting", hu.name, hu.title, hu.waiting));
                }
                if let Some(o) = v.office {
                    lines.push(format!("Developer: {}; bugs {} / {}", o.developer, o.bugs, js_num(o.bug_storage)));
                }
                if v.jammed {
                    lines.push("Jammed: J clears it".into());
                }
            }
            lines.push(if g.touch { "Tap with an empty hand to open it" } else { "E opens it" }.into());
        }
    }
    if h.target.is_empty() {
        h.target = name.clone();
    }
    h.inspector = Some((name, lines));
}

fn dismantle_text(g: &mut Game) -> String {
    let Some(v) = g.target.entity.and_then(|id| dismantle_view(g.sim.world(), id)) else {
        return "Dismantle: point at what to remove".into();
    };
    let mut s = format!("Dismantle {}", v.name);
    if let Some(r) = v.refund {
        s += &format!(": {} back", money(r));
    }
    if v.items_lost > 0 {
        s += &format!(" ({} inside {} lost)", v.items_lost, if v.items_lost == 1 { "is" } else { "are" });
    }
    if g.stacked() > 1 {
        s += if g.touch { "  |  Rotate: the other thing on this cell" } else { "  |  R: the other thing on this cell" };
    }
    s
}

fn tutorial(g: &mut Game, h: &mut Hud) {
    let w = g.sim.world();
    if let Some(t) = tutorial_view(w) {
        h.tutorial = Some((
            format!("Onboarding: step {} of {}", t.step, t.total),
            format!("{}\n\n{}: {}", t.objective, t.speaker, t.narration),
        ));
    } else if let Some(tip) = active_tip(w) {
        h.tutorial = Some(("Tip".into(), tip.text.to_string()));
    }
}

fn research(g: &mut Game) -> Vec<Section> {
    let tutorial_on = !g.sim.state().tutorial.done;
    let next = g.sim.available_research().into_iter().next();
    let w = g.sim.world();
    let v = research_view(w);
    let cash = cash_view(w);
    let mut out = Vec::new();

    let mut pitch = Vec::new();
    if let Some(p) = &v.pitch {
        let price = if p.price > 0.0 { money(p.price) } else { "free".into() };
        let detail = match (p.model_ready, p.requires_model) {
            (false, Some(m)) => format!("Needs model {m} trained first"),
            _ => format!("Unlocks: {}", p.unlocks.join(", ")),
        };
        pitch.push(Button { label: format!("Pitch {}: {} ({price})", p.round, p.name), detail, command: Command::Pitch, enabled: p.affordable });
    }
    match (&v.training, next) {
        (Some(t), _) => pitch.push(Button {
            label: format!("Training {} ({}): {}", t.name, t.model, pct(t.progress)),
            detail: t.seconds_left.map(|s| format!("{}s left", s.round())).unwrap_or("Gets no compute".into()),
            command: Command::Train,
            enabled: false,
        }),
        (None, Some(id)) => {
            let price = cash.as_ref().and_then(|c| c.research.get(id.as_str()).copied()).unwrap_or(0.0);
            let afford = cash.as_ref().is_none_or(|c| c.cash >= price);
            pitch.push(Button {
                label: format!("Start training run ({})", if price > 0.0 { money(price) } else { "free".into() }),
                detail: "Trains on the compute network you aim at, or the first server's".into(),
                command: Command::Train,
                enabled: afford,
            });
        }
        _ => {}
    }
    if !pitch.is_empty() {
        out.push(Section { title: "Funding and models".into(), buttons: pitch });
    }

    let upgrades = v
        .upgrades
        .iter()
        .map(|u| {
            let price = if u.price > 0.0 { money(u.price) } else { "free".into() };
            let (label, enabled) = match u.status {
                UpgradeStatus::Owned => (format!("{} (owned)", u.name), false),
                UpgradeStatus::Available => (format!("{} ({price})", u.name), u.affordable),
                UpgradeStatus::Locked => (format!("{} (opens at {})", u.name, u.round), false),
            };
            Button { label, detail: u.summary.to_string(), command: Command::Buy(u.id.to_string()), enabled }
        })
        .collect();
    out.push(Section { title: "Upgrades".into(), buttons: upgrades });

    let b = |label: &str, detail: &str, command: Command| Button { label: label.into(), detail: detail.into(), command, enabled: true };
    let seed = (g.sim.state().tick as u32).wrapping_mul(2654435761) ^ 0x5eed;
    let mut game = vec![
        b("Save", "K", Command::Save),
        b("Load", "L", Command::Load),
        b("New game", "Start over with the tutorial", Command::Start(Start::Tutorial(seed))),
        b("Sample line", "A Series A line, people and AI together, in a sandbox", Command::Start(Start::SeriesA)),
        b("Garage line", "The people-run first phase, in a sandbox", Command::Start(Start::Garage)),
        b("Sandbox", "An empty map where everything is free", Command::Start(Start::Sandbox(seed))),
    ];
    if tutorial_on {
        game.push(b("Skip tutorial", "Unlock every building now", Command::SkipTutorial));
    }
    out.push(Section { title: "Game".into(), buttons: game });
    out
}
