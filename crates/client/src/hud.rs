//! Everything the HUD shows, in words: the top bar, the hotbar, what the crosshair points at, the
//! inspector, the narrator's notes, the event log, the keys and the Research window. It also says
//! which icon goes with what and how good or bad it is (`Tone`); how that looks is the adapter's
//! business. Numbers come from the sim's views; this only words and lays them out.

use autonation_sim::cash::money;
use autonation_sim::config::{BELT_TIERS, MAIN_MODELS, building, research as research_def};
use autonation_sim::entities::{entity_name, item_words};
use autonation_sim::inspect::{
    IoLine, IoWhat, LeaderboardView, LiveState, MachineStatus, ProductView, StatusState, UpgradeStatus, active_tip, cash_view, company_view, current_round,
    describe_machine, dismantle_view, js_num, known_quirk, leaderboard_view, line_capacity, machine_status, products_view, rate, research_view, tutorial_view, workforce,
};
use autonation_sim::upgrades::ProductProgress;
use autonation_sim::{Entity, EntityType, EventLevel, ItemKind, MachineType, SimEvent};

use crate::build_menu::{BuildMenu, build_menu};
use crate::campus_guide::{self, AreaLabel, storey_name};
use crate::game::{Command, Game, Panel, Start, View, is_run};
use crate::icons::{Icon, Sign};
use crate::machine_panel::{MachinePanel, link_facts, machine_panel};
use crate::place::level_at;
use crate::run::Run;

/// How good or bad something is, for its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tone {
    #[default]
    Plain,
    Good,
    /// short of something, or only just stopped
    Warn,
    /// stopped long enough to need the player, or not possible
    Bad,
}

/// One number of the top bar.
#[derive(Clone, Debug, PartialEq)]
pub struct Stat {
    pub icon: Sign,
    pub label: &'static str,
    pub value: String,
    /// a smaller remark after the value
    pub note: String,
}

/// What the company is working towards: the next pitch.
#[derive(Clone, Debug, PartialEq)]
pub struct Goal {
    pub label: String,
    /// "$12,000 / $20,000", or what else it needs
    pub price: String,
    /// how much of the price is in the bank, 0..1; None where pitches are free
    pub saved: Option<f32>,
    /// the product the round asks for, shipped so far
    pub product: Option<Need>,
}

/// One thing a pitch asks for, and how much of it is there.
#[derive(Clone, Debug, PartialEq)]
pub struct Need {
    pub icon: Icon,
    pub what: String,
    /// "7 / 10"
    pub amount: String,
    /// 0..1
    pub share: f32,
}

impl Need {
    pub fn met(&self) -> bool {
        self.share >= 1.0
    }

    fn cash(cash: f64, price: f64) -> Need {
        let share = if price > 0.0 { (cash / price).clamp(0.0, 1.0) as f32 } else { 1.0 };
        Need { icon: Icon::Sign(Sign::Cash), what: "Cash".into(), amount: format!("{} / {}", money(cash), money(price)), share }
    }

    fn product(p: &ProductProgress) -> Need {
        Need {
            icon: Icon::Item(p.kind),
            what: format!("{} shipped this round", capital(p.name)),
            amount: format!("{} / {}", p.shipped, p.count),
            share: if p.ready { 1.0 } else { p.shipped as f32 / p.count as f32 },
        }
    }

    fn model(name: &str, ready: bool) -> Need {
        let amount = if ready { "trained" } else { "not trained" };
        Need { icon: Icon::Sign(Sign::Model), what: format!("Model {name}"), amount: amount.into(), share: if ready { 1.0 } else { 0.0 } }
    }
}

/// "features" to "Features".
fn capital(words: &str) -> String {
    let mut c = words.chars();
    c.next().map(|first| first.to_uppercase().chain(c).collect()).unwrap_or_default()
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct TopBar {
    pub round: String,
    pub clock: String,
    /// "2x", "Paused"
    pub speed: String,
    pub paused: bool,
    pub stats: Vec<Stat>,
    pub goal: Option<Goal>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    /// the key that picks it ("1"... "0"), if it has one
    pub key: String,
    pub name: String,
    pub icon: Option<Icon>,
    /// "$5,000", or empty in a sandbox
    pub price: String,
    /// there is cash for one now
    pub affordable: bool,
    pub selected: bool,
}

/// How much a button stands out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Weight {
    #[default]
    Normal,
    /// the thing to do next
    Primary,
    /// destroys something
    Danger,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub label: String,
    pub detail: String,
    pub icon: Option<Icon>,
    /// the key that does the same
    pub key: String,
    /// a price or a state ("Owned"), set apart from the label
    pub badge: String,
    pub badge_tone: Tone,
    pub weight: Weight,
    /// for something under way: how far it is, 0..1
    pub progress: Option<f32>,
    /// what it asks for, each with its own bar
    pub needs: Vec<Need>,
    pub command: Command,
    pub enabled: bool,
}

impl Button {
    pub fn new(label: impl Into<String>, command: Command) -> Button {
        Button {
            label: label.into(),
            detail: String::new(),
            icon: None,
            key: String::new(),
            badge: String::new(),
            badge_tone: Tone::Plain,
            weight: Weight::Normal,
            progress: None,
            needs: Vec::new(),
            command,
            enabled: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub title: String,
    /// buttons side by side
    pub columns: usize,
    pub buttons: Vec<Button>,
}

/// The building aimed at.
#[derive(Clone, Debug, PartialEq)]
pub struct Inspector {
    pub icon: Icon,
    pub title: String,
    pub tone: Tone,
    /// how it is doing, in one line
    pub status: String,
    /// (what, how much)
    pub facts: Vec<(String, String)>,
}

/// A card with something to do or know: an onboarding step, a remark of the narrator or a tip.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Note {
    pub title: String,
    /// (this step, steps)
    pub step: Option<(usize, usize)>,
    /// what to do
    pub text: String,
    /// who says `says`, if the narrator speaks
    pub speaker: String,
    pub says: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LogLine {
    pub tone: Tone,
    pub time: String,
    /// set when the narrator says it
    pub speaker: String,
    pub text: String,
}

/// Keys (or gestures) and what they do.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyHint {
    pub keys: Vec<&'static str>,
    pub does: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeyGroup {
    pub title: &'static str,
    pub hints: Vec<KeyHint>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Hud {
    pub top: TopBar,
    pub hotbar: Vec<Slot>,
    /// under the crosshair
    pub target: String,
    pub target_tone: Tone,
    pub inspector: Option<Inspector>,
    pub note: Option<Note>,
    /// recent events, newest last
    pub log: Vec<LogLine>,
    /// the keys that matter now, or all of them; with a window open, how to use it
    pub keys: Vec<KeyGroup>,
    pub notice: Option<String>,
    /// how fast the game draws, when asked for: the frames a second, and the rest
    pub frames: Option<(String, String)>,
    /// the Research window, when open
    pub research: Option<Vec<Section>>,
    /// names over the areas, on the map
    pub areas: Vec<AreaLabel>,
    /// the build menu, when open
    pub build_menu: Option<BuildMenu>,
    /// the panel of one machine, when open
    pub machine: Option<MachinePanel>,
    pub crosshair: bool,
}

/// Titles of the windows.
pub const RESEARCH_TITLE: &str = "Research";
pub const BUILD_TITLE: &str = "Build";
/// Titles of a building's lists.
pub const NEEDS: &str = "Needs";
pub const MAKES: &str = "Makes";
pub const INSIDE: &str = "Inside";
/// Shown until the mouse is captured.
pub const CLICK_TO_PLAY: (&str, &str) = ("Click to play", "Walk the factory floor and build");

/// The window the HUD is designed for, in logical pixels.
const DESIGN: (f32, f32) = (1440.0, 810.0);

/// How much bigger or smaller than designed to draw the HUD on a window of this size, so it takes the
/// same share of a 1080p and a 1440p screen. A touch screen never gets it bigger: its buttons have
/// their own size.
pub fn ui_scale(width: f32, height: f32, touch: bool) -> f32 {
    (width / DESIGN.0).min(height / DESIGN.1).clamp(0.6, if touch { 1.0 } else { 4.0 })
}

fn secs(ticks: u64) -> String {
    let s = ticks / 20;
    format!("{}:{:02}", s / 60, s % 60)
}

pub(crate) fn pct(x: f64) -> String {
    format!("{}%", (x * 100.0).round())
}

/// "$5,000", or "Free".
fn price(p: f64) -> String {
    if p > 0.0 { money(p) } else { "Free".into() }
}

pub(crate) fn tone_of(s: &MachineStatus) -> Tone {
    match s.state {
        StatusState::Live(LiveState::Working) => Tone::Good,
        _ if s.alert => Tone::Bad,
        _ => Tone::Warn,
    }
}

/// The icon of what a building takes or gives.
fn io_icon(l: &IoLine) -> Option<Icon> {
    match l.what {
        IoWhat::Item => l.kind.map(Icon::Item),
        IoWhat::Crew => Some(Icon::Item(ItemKind::Junior)),
        IoWhat::Power => Some(Icon::Sign(Sign::Power)),
        IoWhat::Compute => Some(Icon::Sign(Sign::Compute)),
        IoWhat::Training => Some(Icon::Sign(Sign::Model)),
        IoWhat::Ship => Some(Icon::Sign(Sign::Cash)),
        IoWhat::Nothing => None,
    }
}

/// One thing a building needs or makes: "User stories", "12/min (input port)".
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub icon: Option<Icon>,
    pub name: String,
    pub detail: String,
    pub tone: Tone,
}

pub(crate) fn row(l: &IoLine) -> Row {
    let (name, detail) = l.text.split_once(": ").unwrap_or((&l.text, ""));
    Row { icon: io_icon(l), name: name.into(), detail: detail.into(), tone: Tone::Plain }
}

pub fn hud(g: &mut Game, recording: bool) -> Hud {
    let mut h = Hud { crosshair: g.view == View::Walk && g.panel.is_none() && !recording, top: top(g), ..Hud::default() };
    if recording {
        return h;
    }
    hotbar(g, &mut h);
    target(g, &mut h);
    h.note = note(g);
    h.log = log(g, h.note.as_ref());
    h.notice = g.notice.as_ref().map(|(t, _)| t.clone());
    h.frames = if g.show_frames { crate::frames::readout(&g.frames, &g.screen) } else { None };
    match g.panel {
        Some(Panel::Research) => h.research = Some(research(g)),
        Some(Panel::Build) => h.build_menu = Some(build_menu(g)),
        Some(Panel::Machine(id)) => h.machine = machine_panel(g, id),
        None => {}
    }
    h.areas = campus_guide::labels(g);
    h.keys = keys(g);
    h
}

fn keys(g: &mut Game) -> Vec<KeyGroup> {
    let k = |keys: &[&'static str], does: &str| KeyHint { keys: keys.to_vec(), does: does.into() };
    let one = |title: &'static str, hints: Vec<KeyHint>| vec![KeyGroup { title, hints }];
    // a window says how to use it
    if let Some(panel) = g.panel {
        let mut hints = Vec::new();
        if g.touch {
            hints.push(k(&["Tap"], if panel == Panel::Build { "Build it" } else { "Use a button" }));
            hints.push(k(&["Drag"], "Scroll"));
            return one("", hints);
        }
        match panel {
            Panel::Build => hints.extend([k(&["Click"], "Build it"), k(&["1", "-", "0"], "Put on the hotbar"), k(&["Q"], "Close")]),
            Panel::Machine(_) => hints.push(k(&["E"], "Close")),
            Panel::Research => hints.push(k(&["Tab"], "Close")),
        }
        return one("", hints);
    }
    // the on-screen buttons say what they do
    if g.touch {
        return Vec::new();
    }
    if g.view == View::Overhead {
        let here = level_at(g.overhead.focus.y);
        return one(
            storey_name(here),
            vec![
                k(&["X"], storey_name(1 - here)),
                k(&["W", "A", "S", "D"], "Move"),
                k(&["Q", "E"], "Turn"),
                k(&["Wheel"], "Zoom"),
                k(&["Tab"], "Research"),
                k(&["M"], "Back on foot"),
            ],
        );
    }
    if g.all_keys {
        return vec![
            KeyGroup {
                title: "Move",
                hints: vec![
                    k(&["W", "A", "S", "D"], "Walk"),
                    k(&["Shift"], "Run"),
                    k(&["Space"], "Jump"),
                    k(&["M"], "Map"),
                ],
            },
            KeyGroup {
                title: "Build",
                hints: vec![
                    k(&["Q"], "Build menu"),
                    k(&["1", "-", "0"], "Hotbar"),
                    k(&["Wheel"], "Next on the hotbar"),
                    k(&["Click"], "Build, or start and end a belt"),
                    k(&["Right click"], "Put away"),
                    k(&["R"], "Rotate"),
                    k(&["F"], "Dismantle"),
                    k(&["Z"], "Undo"),
                ],
            },
            KeyGroup {
                title: "Machines",
                hints: vec![
                    k(&["E"], "Open"),
                    k(&["U"], "Upgrade"),
                    k(&["T"], "Automate"),
                    k(&["Y"], "Rehire"),
                    k(&["J"], "Clear a jam"),
                ],
            },
            KeyGroup {
                title: "Game",
                hints: vec![
                    k(&["Tab"], "Research"),
                    k(&["P"], "Pause"),
                    k(&["-", "+"], "Speed"),
                    k(&["N"], "Sound on or off"),
                    k(&["[", "]"], "Volume"),
                    k(&["F3"], "Frame rate"),
                    k(&["K"], "Save"),
                    k(&["L"], "Load"),
                    k(&["H"], "Hide this list"),
                ],
            },
        ];
    }
    let all = k(&["H"], "All keys");
    if g.dismantling {
        let mut hints = vec![k(&["Click"], "Remove")];
        if g.stacked() > 1 {
            hints.push(k(&["R"], "The other thing here"));
        }
        hints.extend([k(&["Z"], "Undo"), k(&["F"], "Done"), all]);
        return one("Dismantle", hints);
    }
    if let Some(ty) = g.hand {
        if g.run_from.is_some() {
            return one(
                "Build",
                vec![k(&["Click"], "Lay it to here"), k(&["R"], "Turn the other way"), k(&["Right click"], "Cancel"), all],
            );
        }
        return one(
            "Build",
            vec![
                k(&["Click"], if is_run(ty) { "Start here, click again at the end" } else { "Build" }),
                k(&["R"], "Rotate"),
                k(&["Z"], "Undo"),
                k(&["Right click"], "Put away"),
                all,
            ],
        );
    }
    let mut hints = Vec::new();
    let machine = g.target.entity.and_then(|id| g.sim.state().machine(id));
    if let Some(m) = machine {
        hints.push(k(&["E"], "Open"));
        hints.push(k(&["R"], "Rotate"));
        if m.stall == Some(autonation_sim::StallReason::Jammed) {
            hints.push(k(&["J"], "Clear the jam"));
        }
    }
    hints.extend([k(&["Q"], "Build menu"), k(&["F"], "Dismantle"), k(&["Tab"], "Research"), all]);
    one("", hints)
}

fn top(g: &mut Game) -> TopBar {
    let speed = if g.speed == 0 { "Paused".to_string() } else { format!("{}x", g.speed) };
    let st = g.sim.state();
    let clock = secs(st.tick);
    let shipped = st.stats.shipped;
    // the main ones fit; after the IPO they keep coming
    let (models, older) = match st.unlocked_models.as_slice() {
        [older @ .., last] if older.len() >= MAIN_MODELS.len() => (last.clone(), format!("and {} older", older.len())),
        all => (all.join(", "), String::new()),
    };
    // the model only matters once an agent can run it
    let agents = g.sim.buildable_types().contains(&EntityType::Machine(MachineType::Server));
    let next = g.sim.milestone_progress();
    let w = g.sim.world();
    let cash = cash_view(w).map(|c| c.cash);
    let people = workforce(w);
    let stat = |icon, label, value: String, note: String| Stat { icon, label, value, note };
    let mut stats = vec![stat(Sign::Valuation, "Valuation", money(company_view(w).valuation), String::new())];
    if let Some(c) = cash {
        stats.push(stat(Sign::Cash, "Cash", money(c), String::new()));
    }
    stats.push(stat(Sign::Shipped, "Shipped", shipped.to_string(), String::new()));
    stats.push(stat(Sign::People, "People", people.developers.to_string(), format!("{} human", pct(people.human_work))));
    if agents {
        stats.push(stat(Sign::Model, "Model", models, older));
    }
    if let Some(board) = leaderboard_view(w)
        && let Some(best) = board.bests.first()
    {
        let place = board.standings.iter().position(|s| s.ours).map_or(0, |i| i + 1);
        stats.push(stat(Sign::Valuation, "Benchmark", points(best.1), format!("number {place} of {}", board.standings.len())));
    }
    let goal = next.map(|n| {
        let paying = cash.filter(|_| n.price > 0.0);
        let price = match (n.requires_model.filter(|_| !n.model_ready), paying) {
            (Some(m), _) => format!("Needs model {m}"),
            (None, Some(c)) => format!("{} / {}", money(c), money(n.price)),
            (None, None) => "Free".into(),
        };
        Goal {
            label: format!("Next pitch: {}", n.round),
            price,
            saved: paying.map(|c| (c / n.price).clamp(0.0, 1.0) as f32),
            product: n.product.as_ref().map(Need::product),
        }
    });
    TopBar { round: current_round(w).to_string(), clock, speed, paused: g.speed == 0, stats, goal }
}

fn hotbar(g: &mut Game, h: &mut Hud) {
    let slot = g.slot();
    let charges = autonation_sim::cash::charges(g.sim.state());
    let cash = g.sim.state().company.cash;
    let bar = g.hotbar();
    h.hotbar = bar
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let cost = s.filter(|_| charges).map(|ty| {
                let tier = g.lay_tier(ty).unwrap_or(0);
                autonation_sim::cash::price_of(ty, tier)
            });
            let hand = i == 0;
            Slot {
                key: match i {
                    1..=9 => i.to_string(),
                    10 => "0".into(),
                    _ => String::new(),
                },
                name: s.map(entity_name).unwrap_or(if hand { "Hand" } else { "" }).to_string(),
                icon: s.map(Icon::Type).or(hand.then_some(Icon::Sign(Sign::Hand))),
                price: cost.map(money).unwrap_or_default(),
                affordable: cost.is_none_or(|c| cash >= c),
                // something in hand that is on no slot leaves the whole bar unselected
                selected: i == slot && *s == g.hand && !g.dismantling,
            }
        })
        .collect();
}

/// What a click does with a belt or line in hand: start a run, or lay the one drawn, for how much.
fn run_text(ty: EntityType, run: &Run, started: bool) -> (String, Tone) {
    let name = entity_name(ty).to_lowercase();
    let n = run.pieces.len();
    let what = if n == 1 { a(&name) } else { format!("{n} {name}s") };
    if let Some(why) = &run.problem {
        let what = if started { format!("lay this {name}") } else { format!("start {} here", a(&name)) };
        return (format!("Can't {what}. {why}"), Tone::Bad);
    }
    let text = match (started, run.from, run.into) {
        (false, Some(from), _) if from == entity_name(ty) => format!("Continue this {name}"),
        (false, Some(from), _) => format!("Start {} at the {from}", a(&name)),
        (false, None, _) => format!("Start {} here", a(&name)),
        (true, _, into) => {
            let to = into.map(|i| format!(" into the {i}")).unwrap_or_default();
            let price = run.price.map(|p| format!(" for {}", money(p))).unwrap_or_default();
            if n == 0 { format!("Turn this {name}{to}") } else { format!("Lay {what}{to}{price}") }
        }
    };
    (text, Tone::Good)
}

fn target(g: &mut Game, h: &mut Hud) {
    // an open window says it all
    if g.view != View::Walk || g.panel.is_some() {
        return;
    }
    if let (Some(ty), Some(_)) = (g.hand, g.target.anchor) {
        let price = g.hand_price().map(|p| format!(" for {}", money(p))).unwrap_or_default();
        (h.target, h.target_tone) = match (&g.target.blocked, &g.target.run) {
            (_, Some(run)) => run_text(ty, run, g.run_from.is_some()),
            (Some(why), _) => (format!("Can't build {} here. {why}", a(entity_name(ty))), Tone::Bad),
            (None, _) => match g.target.manages {
                Some(n) => (format!("Build {}{price}: {n} {} within its reach", a(entity_name(ty)), if n == 1 { "agent" } else { "agents" }), if n > 0 { Tone::Good } else { Tone::Warn }),
                None => (format!("Build {}{price}", a(entity_name(ty))), Tone::Good),
            },
        };
    }
    if g.dismantling {
        h.target = dismantle_text(g);
        h.target_tone = Tone::Warn;
    }
    let Some(id) = g.target.entity else { return };
    let Some(e) = g.sim.state().entities.get(&id).cloned() else { return };
    let mut i = Inspector {
        icon: Icon::Type(e.ty()),
        title: entity_name(e.ty()).to_string(),
        tone: Tone::Plain,
        status: String::new(),
        facts: Vec::new(),
    };
    let mut fact = |what: &str, much: String| i.facts.push((what.into(), much));
    match &e {
        Entity::Belt(b) => {
            let t = &BELT_TIERS[b.tier];
            fact("Tier", t.name.to_string());
            fact("Carries", format!("{} items/s", js_num(t.capacity)));
            if let Some(item) = &b.item {
                fact("On it", item_words(item.kind).to_string());
            }
        }
        Entity::Line(l) => {
            let c = line_capacity(l);
            fact("Tier", c.name.to_string());
            fact("Carries", format!("{} {}", js_num(c.capacity), c.unit.key()));
        }
        Entity::Machine(m) => {
            let w = g.sim.world();
            if let Some(model) = &m.model {
                fact("Model", model.clone());
            }
            for (what, much) in link_facts(w, id) {
                fact(&what, much);
            }
            if let Some(v) = describe_machine(w, id) {
                if building(m.ty).link.is_none() {
                    fact("Speed", pct(v.speed));
                }
                let net = |n: &autonation_sim::inspect::NetLink| {
                    if n.connected { format!("network at {}", pct(n.ratio)) } else { "not connected".into() }
                };
                if let Some(p) = &v.power {
                    fact("Power", format!("{} MW, {}", js_num(p.demand), net(p)));
                }
                if let Some(c) = &v.compute {
                    fact("Compute", format!("{} tok/s, {}", js_num(c.demand), net(c)));
                }
                if let Some(b) = v.buffer {
                    fact("Input", format!("{} / {}", b.count, js_num(b.capacity)));
                }
                if let Some(m) = &v.manages {
                    fact("Manages", format!("{} {}, +{}", m.agents, if m.agents == 1 { "agent" } else { "agents" }, pct(m.boost)));
                }
                if let Some(boost) = v.managed {
                    fact("Managed", format!("+{}", pct(boost)));
                }
                if let Some(s) = v.supplies {
                    fact("Supplies", format!("{} {}", rate(s.amount), s.unit.key()));
                }
                if let Some(f) = v.failure_rate {
                    fact("Failure rate", format!("{} on the spec sheet", pct(f)));
                }
                if let Some(hu) = v.human {
                    let state = if hu.staffed { "at work" } else { "nobody here" };
                    fact(hu.title, format!("{}, {state}; {} waiting", hu.name, hu.waiting));
                }
                if let Some(o) = v.office {
                    fact("Developer", o.developer.to_string());
                    fact("Bugs", format!("{} / {}", o.bugs, js_num(o.bug_storage)));
                }
            }
            if let Some(s) = machine_status(w, id) {
                i.tone = tone_of(&s);
                i.status = s.message;
            }
        }
    }
    h.inspector = Some(i);
}

/// "an Office", "a University".
fn a(name: &str) -> String {
    format!("{} {name}", if name.starts_with(['A', 'E', 'I', 'O']) { "an" } else { "a" })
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

/// The onboarding step, else what the narrator just said, else a word about the campus, else a tip.
fn note(g: &mut Game) -> Option<Note> {
    if let Some(t) = tutorial_view(g.sim.world()) {
        return Some(Note {
            title: "Onboarding".into(),
            step: Some((t.step, t.total)),
            text: t.objective.into(),
            speaker: t.speaker.into(),
            says: t.narration.into(),
        });
    }
    if let Some((SimEvent { speaker: Some(who), text, .. }, _)) = &g.said {
        return Some(Note { title: "Message".into(), speaker: who.clone(), says: text.clone(), ..Note::default() });
    }
    if let Some(n) = campus_guide::note(g) {
        return Some(n);
    }
    active_tip(g.sim.world()).map(|tip| Note { title: "Tip".into(), text: tip.text.into(), ..Note::default() })
}

fn log(g: &Game, note: Option<&Note>) -> Vec<LogLine> {
    let mut lines: Vec<LogLine> = g
        .log
        .iter()
        .rev()
        // the note already says it
        .filter(|e| note.is_none_or(|n| n.says != e.text))
        .take(4)
        .map(|e| LogLine {
            tone: match e.level {
                EventLevel::Warn => Tone::Bad,
                EventLevel::Success => Tone::Good,
                EventLevel::Info => Tone::Plain,
            },
            time: secs(e.tick),
            speaker: e.speaker.clone().unwrap_or_default(),
            text: e.text.clone(),
        })
        .collect();
    lines.reverse();
    lines
}

/// Benchmark points, as the leaderboard writes them.
fn points(p: f64) -> String {
    format!("{p:.2}")
}

/// The benchmark after the IPO: who leads, the model on its way to a score, and our personal bests.
fn leaderboard(board: &LeaderboardView) -> Vec<Section> {
    let row = |label: String, detail: String, badge: String, tone: Tone| Button {
        detail,
        badge,
        badge_tone: tone,
        enabled: false,
        ..Button::new(label, Command::ToggleResearch)
    };
    let standings = board.standings.iter().enumerate().map(|(i, s)| {
        let detail = match (s.ours, board.bests.first()) {
            (true, Some(b)) => format!("With model {}", b.0),
            _ => String::new(),
        };
        row(format!("{}. {}", i + 1, s.name), detail, format!("{} points", points(s.points)), if s.ours { Tone::Good } else { Tone::Plain })
    });
    let mut bests: Vec<Button> = Vec::new();
    if let Some((model, held, hold)) = &board.trial {
        bests.push(Button {
            progress: Some(*held as f32 / *hold as f32),
            icon: Some(Icon::Sign(Sign::Clock)),
            ..row(format!("Model {model} is taking the test"), "It counts once the model keeps full speed that long".into(), format!("{held} / {hold} s"), Tone::Plain)
        });
    }
    bests.extend(board.bests.iter().enumerate().map(|(i, (model, score, minutes))| Button {
        icon: Some(Icon::Sign(Sign::Done)),
        ..row(format!("Model {model}"), format!("{} min after the IPO", minutes.round()), format!("{} points", points(*score)), if i == 0 { Tone::Good } else { Tone::Plain })
    }));
    if bests.is_empty() {
        bests.push(row("No score yet".into(), "The benchmark takes the best model that an agent runs at full speed".into(), String::new(), Tone::Plain));
    }
    vec![
        Section { title: "Benchmark leaderboard".into(), columns: 3, buttons: standings.collect() },
        Section { title: "Personal bests".into(), columns: 3, buttons: bests },
    ]
}

fn research(g: &mut Game) -> Vec<Section> {
    let tutorial_on = !g.sim.state().tutorial.done;
    let next = g.sim.available_research().into_iter().next();
    let w = g.sim.world();
    let v = research_view(w);
    let cash = cash_view(w);
    let mut out = Vec::new();
    let short = |ok: bool| if ok { Tone::Good } else { Tone::Bad };

    let mut pitch = Vec::new();
    if let Some(p) = &v.pitch {
        pitch.push(Button {
            detail: format!("Unlocks:\n{}", p.unlocks.join("\n")),
            icon: Some(Icon::Sign(Sign::Pitch)),
            badge: price(p.price),
            badge_tone: short(p.affordable),
            weight: Weight::Primary,
            needs: v
                .cash
                .map(|c| Need::cash(c, p.price))
                .into_iter()
                .chain(p.product.as_ref().map(Need::product))
                .chain(p.requires_model.map(|m| Need::model(m, p.model_ready)))
                .collect(),
            enabled: p.affordable,
            ..Button::new(p.name, Command::Pitch)
        });
    }
    match (&v.training, next) {
        (Some(t), _) => pitch.push(Button {
            detail: t.seconds_left.map(|s| format!("{}s left", s.round())).unwrap_or("Gets no compute".into()),
            icon: Some(Icon::Sign(Sign::Model)),
            badge: pct(t.progress),
            progress: Some(t.progress as f32),
            enabled: false,
            ..Button::new(format!("Training {} ({})", t.name, t.model), Command::Train)
        }),
        (None, Some(id)) => {
            let cost = cash.as_ref().and_then(|c| c.research.get(id.as_str()).copied()).unwrap_or(0.0);
            let afford = cash.as_ref().is_none_or(|c| c.cash >= cost);
            let where_ = "Trains on the compute network you aim at, or the first server's";
            let quirk = research_def(&id).and_then(|r| known_quirk(r.unlocks_model));
            let (label, detail) = match (research_def(&id), quirk) {
                (Some(r), Some(q)) => (
                    format!("Train model {}", r.unlocks_model),
                    format!("{}: it {}. {} makes up for it.\n{where_}", q.name, q.what, capital(&a(entity_name(q.counter.into())))),
                ),
                _ => ("Start training run".to_string(), where_.to_string()),
            };
            pitch.push(Button {
                detail,
                icon: Some(Icon::Sign(Sign::Model)),
                badge: price(cost),
                badge_tone: short(afford),
                enabled: afford,
                ..Button::new(label, Command::Train)
            });
        }
        _ => {}
    }
    if !pitch.is_empty() {
        out.push(Section { title: "Funding and models".into(), columns: 2, buttons: pitch });
    }

    if let Some(board) = leaderboard_view(w) {
        out.extend(leaderboard(&board));
    }

    let products = products_view(w);
    if !products.is_empty() {
        let row = |p: &ProductView| Button {
            detail: match p.revenue {
                Some(_) => format!("{} shipped, each adds {} to the valuation", p.shipped, money(p.value)),
                None => format!("{} shipped", p.shipped),
            },
            icon: Some(Icon::Item(p.kind)),
            badge: p.revenue.map(|r| format!("sells for {}", money(r))).unwrap_or_else(|| money(p.value)),
            enabled: false,
            ..Button::new(capital(p.name), Command::ToggleResearch)
        };
        out.push(Section { title: "Products".into(), columns: 3, buttons: products.iter().map(row).collect() });
    }

    let upgrades = v
        .upgrades
        .iter()
        .map(|u| {
            let (icon, badge, badge_tone) = match u.status {
                UpgradeStatus::Owned => (Some(Icon::Sign(Sign::Done)), "Owned".to_string(), Tone::Plain),
                UpgradeStatus::Available => (None, price(u.price), short(u.affordable)),
                UpgradeStatus::Locked => (Some(Icon::Sign(Sign::Locked)), format!("Opens at {}", u.round), Tone::Plain),
            };
            Button {
                detail: u.summary.to_string(),
                icon,
                badge,
                badge_tone,
                enabled: u.status == UpgradeStatus::Available && u.affordable,
                ..Button::new(u.name, Command::Buy(u.id.to_string()))
            }
        })
        .collect();
    out.push(Section { title: "Upgrades".into(), columns: 3, buttons: upgrades });

    let b = |label: &str, key: &str, detail: &str, command: Command| Button {
        detail: detail.into(),
        key: if g.touch { String::new() } else { key.into() },
        ..Button::new(label, command)
    };
    let sound = g.sound.settings;
    let mute = if sound.muted { "Turn sound on" } else { "Turn sound off" };
    let sounds = vec![
        Button { badge: sound.words(), ..b(mute, "N", "", Command::ToggleMute) },
        b("Softer", "[", "", Command::Softer),
        b("Louder", "]", "", Command::Louder),
    ];
    out.push(Section { title: "Sound".into(), columns: 3, buttons: sounds });
    let seed = (g.sim.state().tick as u32).wrapping_mul(2654435761) ^ 0x5eed;
    let mut game = vec![
        b("Save", "K", "Keep this company for later", Command::Save),
        b("Load", "L", "Back to the last save", Command::Load),
        b("New game", "", "Start over with the tutorial", Command::Start(Start::Tutorial(seed))),
        b("Sample line", "", "A Series A line, people and AI together, in a sandbox", Command::Start(Start::SeriesA)),
        b("Garage line", "", "The people-run first phase, in a sandbox", Command::Start(Start::Garage)),
        b("Seed line", "", "The Garage line with an AI lab at its end, in a sandbox", Command::Start(Start::Seed)),
        b("Product line", "", "Everything a round has asked for so far, made in one line, in a sandbox", Command::Start(Start::Products)),
        b("Company line", "", "Agents only: model 3.0, its docs, agent suites and a Boardroom, in a sandbox", Command::Start(Start::Company)),
        b("Halls line", "", "A swarm, its manager, a turbine hall and a GPU hall in the yard, in a sandbox", Command::Start(Start::Halls)),
        b("Public company", "", "After the IPO: model 6.0 at work and on the leaderboard, in a sandbox", Command::Start(Start::AfterIpo)),
        b("Sandbox", "", "An empty map where everything is free", Command::Start(Start::Sandbox(seed))),
    ];
    if tutorial_on {
        game.push(b("Skip tutorial", "", "Unlock every building now", Command::SkipTutorial));
    }
    out.push(Section { title: "Game".into(), columns: 4, buttons: game });
    out
}
