//! Everything the HUD shows, in words: the top bar, the hotbar, what the crosshair points at, the
//! inspector, the narrator's notes, the event log, the keys and the Research window. It also says
//! which icon goes with what and how good or bad it is (`Tone`); how that looks is the adapter's
//! business. Numbers come from the sim's views; this only words and lays them out.

use autonation_sim::cash::money;
use autonation_sim::config::{BELT_TIERS, MAIN_MODELS, Unit, building, research as research_def};
use autonation_sim::entities::{entity_name, item_words};
use autonation_sim::inspect::{
    BuildingIoView, IoLine, IoWhat, LeaderboardView, LiveState, MachineStatus, ProductView, StatusState, SupplyView, UpgradeStatus, UpgradeView, cash_view, company_view, current_round,
    describe_machine, dismantle_view, js_num, leaderboard_view, line_capacity, machine_io, machine_status, posts_view, products_view, rate, research_view, workforce,
};
use autonation_sim::sprints::sprint_view;
use autonation_sim::upgrades::ProductProgress;
use autonation_sim::{Entity, EntityType, EventLevel, ItemKind, MachineType};

use crate::build_menu::{BuildMenu, build_menu, in_hand};
use crate::cinema;
use crate::campus_guide::{self, AreaLabel, storey_name};
use crate::glossary::{self, Glossary};
use crate::errands;
use crate::guidance::{self, Objectives};
use crate::game::{Command, Game, Panel, View, is_run};
use crate::clients;
use crate::gear::{self, Copier, Gear};
use crate::icons::{Icon, Sign};
use crate::keys::Bind;
use crate::machine_panel::{self, MachinePanel, link_facts, machine_panel};
use crate::menu;
use crate::place::level_at;
use crate::run::Run;
use crate::talk::{self, Conversation};
use crate::shop;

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

/// The building aimed at, or the one in hand on its way to a place.
#[derive(Clone, Debug, PartialEq)]
pub struct Inspector {
    pub icon: Icon,
    pub title: String,
    pub tone: Tone,
    /// how it is doing, in one line
    pub status: String,
    /// what it does: for the one in hand, to read before paying
    pub summary: String,
    /// (what, how much)
    pub facts: Vec<(String, String)>,
}

/// A card with something to know: a remark of the narrator, an explanation or a hint.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Note {
    pub title: String,
    pub icon: Option<Icon>,
    /// what to know or do
    pub text: String,
    /// who says `says`, if the narrator speaks
    pub speaker: String,
    pub says: String,
    pub keys: Vec<KeyHint>,
    /// which card this is, for `Command::GotIt`
    pub tip: String,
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
    pub keys: Vec<String>,
    /// from the first of the two keys to the second
    pub range: bool,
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
    /// what there is to do in this round
    pub objectives: Option<Objectives>,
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
    /// what the laptop or the company car lists, when open: the window's title and its buttons
    pub list: Option<(&'static str, Vec<Section>)>,
    /// the glossary, when open
    pub glossary: Option<Glossary>,
    /// names over the areas, on the map
    pub areas: Vec<AreaLabel>,
    /// the build menu, when open
    pub build_menu: Option<BuildMenu>,
    /// the panel of one machine, when open
    pub machine: Option<MachinePanel>,
    /// what somebody says, and what can be said to that
    pub conversation: Option<Conversation>,
    /// the title screen or the pause menu, when open: nothing else shows then
    pub menu: Option<menu::Screen>,
    /// what is drawn over the opening while it plays: nothing else shows then
    pub cinema: Option<cinema::Shown>,
    pub crosshair: bool,
}

/// Titles of the windows.
pub const RESEARCH_TITLE: &str = "Research";
pub const BUILD_TITLE: &str = "Build";
/// Titles of a building's lists.
pub const NEEDS: &str = "Needs";
pub const MAKES: &str = "Makes";
pub const INSIDE: &str = "Inside";
/// The same on the cards beside the view.
pub const TAKES: &str = "Takes";
pub const SUPPLIES: &str = "Supplies";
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

/// Time played: "0:12:40".
pub(crate) fn play_time(ticks: u64) -> String {
    let s = ticks / 20;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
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
        IoWhat::Crew => Some(Icon::Sign(Sign::People)),
        IoWhat::Research => Some(Icon::Item(ItemKind::ReviewedPaper)),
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

/// What goes in and what comes out, for the cards beside the view: "Takes" and "Supplies", a thing a line. What
/// a building has none of is left out. The power and compute it draws have lines of their own there; `gives`
/// is what a generator or a server supplies.
pub(crate) fn flows(io: &BuildingIoView, gives: Option<SupplyView>) -> Vec<(String, String)> {
    let list = |lines: &[IoLine]| lines.iter().filter_map(flow).collect::<Vec<_>>();
    let (takes, mut supplies) = (list(&io.needs), list(&io.makes));
    if let Some(s) = gives {
        let what = if s.unit == Unit::MW { "Power" } else { "Compute" };
        supplies.push(format!("{what}, {} {}", rate(s.amount), s.unit.key()));
    }
    [(TAKES, takes), (SUPPLIES, supplies)].into_iter().filter(|(_, l)| !l.is_empty()).map(|(what, l)| (what.into(), l.join("\n"))).collect()
}

/// "Code blocks, up to 30/min". None for what isn't handed over: power and compute, a condition, a remark.
fn flow(l: &IoLine) -> Option<String> {
    // the text without the port at its end
    let text = l.text.rsplit_once(" (").filter(|(_, port)| port.ends_with(" port)")).map_or(l.text.as_str(), |(text, _)| text);
    let name = text.split_once(": ").map_or(text, |(name, _)| name);
    // what a link carries is not by the minute, and stands on its own line
    let by_the_minute = l.amount.filter(|_| !text.contains(Unit::ItemsS.key()));
    match l.what {
        IoWhat::Ship if l.kind.is_none() => Some("Cash and valuation".into()),
        IoWhat::Crew => Some(name.split_once(". ").map_or(name, |(who, _)| who).into()),
        IoWhat::Item | IoWhat::Research | IoWhat::Ship => Some(by_the_minute.map_or(name.into(), |n| format!("{name}, up to {}/min", rate(n)))),
        IoWhat::Training if text.contains(": ") => Some(name.into()),
        IoWhat::Power | IoWhat::Compute | IoWhat::Training | IoWhat::Nothing => None,
    }
}

pub fn hud(g: &mut Game, recording: bool) -> Hud {
    let frames = |g: &Game| if g.show_frames { crate::frames::readout(&g.frames, &g.screen, &g.load) } else { None };
    if let Some(menu) = menu::screen(g) {
        return Hud { menu: Some(menu), notice: g.notice.as_ref().map(|(t, _)| t.clone()), frames: frames(g), ..Hud::default() };
    }
    if let Some(cinema) = cinema::shown(g) {
        return Hud { cinema: Some(cinema), notice: g.notice.as_ref().map(|(t, _)| t.clone()), frames: frames(g), ..Hud::default() };
    }
    let mut h = Hud { crosshair: g.view == View::Walk && g.panel.is_none() && !recording, top: top(g), ..Hud::default() };
    if recording {
        return h;
    }
    hotbar(g, &mut h);
    target(g, &mut h);
    h.objectives = shop::brief(g).or_else(|| guidance::objectives(g));
    h.note = guidance::card(g);
    // a phone has no room for all three on its left side; while building, the note is the one that can wait
    if g.touch && h.inspector.is_some() && h.note.is_some() {
        if g.hand.is_some() {
            h.note = None;
        } else {
            h.objectives = None;
        }
    }
    h.log = log(g, h.note.as_ref());
    h.notice = g.notice.as_ref().map(|(t, _)| t.clone());
    h.frames = frames(g);
    match g.panel {
        Some(Panel::Research) => h.research = Some(research(g)),
        Some(Panel::Clients) => h.list = Some((clients::TITLE, clients::window(g))),
        Some(Panel::Glossary) => h.glossary = glossary::window(g),
        Some(Panel::Build) => h.build_menu = Some(build_menu(g)),
        Some(Panel::Machine(id)) => h.machine = machine_panel(g, id),
        Some(Panel::Laptop) => h.list = Some((gear::LAPTOP_TITLE, gear::laptop(g))),
        Some(Panel::Car) => h.list = Some((gear::CAR_TITLE, gear::car(g))),
        Some(Panel::Talk) => h.conversation = talk::conversation(g),
        None => {}
    }
    h.areas = campus_guide::labels(g);
    h.keys = keys(g);
    h
}

fn keys(g: &mut Game) -> Vec<KeyGroup> {
    let own = g.settings.keys.clone();
    // gestures and Esc, which are fixed; and keys, which are the player's
    let k = |keys: &[&'static str], does: &str| KeyHint { keys: keys.iter().map(|k| k.to_string()).collect(), range: false, does: does.into() };
    let b = |binds: &[Bind], does: &str| KeyHint { keys: binds.iter().map(|b| own.cap(*b)).collect(), range: false, does: does.into() };
    let hotbar = |does: &str| KeyHint { range: true, ..b(&[Bind::Slot1, Bind::Slot10], does) };
    let walk = [Bind::Forward, Bind::Left, Bind::Back, Bind::Right];
    let one = |title: &'static str, hints: Vec<KeyHint>| vec![KeyGroup { title, hints }];
    // a window says how to use it
    if let Some(panel) = g.panel {
        let mut hints = Vec::new();
        if g.touch {
            let tap = match panel {
                Panel::Build => "Build it",
                Panel::Talk => "Say it",
                _ => "Use a button",
            };
            hints.push(k(&["Tap"], tap));
            if panel != Panel::Talk {
                hints.push(k(&["Drag"], "Scroll"));
            }
            return one("", hints);
        }
        match panel {
            Panel::Build => hints.extend([k(&["Click"], "Build it"), hotbar("Put on the hotbar"), b(&[Bind::BuildMenu], "Close")]),
            Panel::Machine(_) => hints.push(b(&[Bind::Open], "Close")),
            // the replies have their keys on them
            Panel::Talk => hints.push(b(&[Bind::Open], "Leave")),
            Panel::Research => hints.push(b(&[Bind::Research], "Close")),
            Panel::Clients => hints.push(b(&[Bind::Clients], "Close")),
            Panel::Glossary => hints.extend([k(&["Click"], "Read about it"), b(&[Bind::Glossary], "Close")]),
            Panel::Laptop => hints.push(b(&[Bind::Laptop], "Close")),
            Panel::Car => hints.push(b(&[Bind::CompanyCar], "Close")),
        }
        return one("", hints);
    }
    // the on-screen buttons say what they do
    if g.touch {
        return Vec::new();
    }
    if g.view == View::Overhead {
        let here = level_at(g.overhead.focus.y);
        let mut hints = vec![
            b(&[Bind::Storey], storey_name(1 - here)),
            b(&walk, "Move"),
            b(&[Bind::TurnLeft, Bind::TurnRight], "Turn"),
            k(&["Wheel"], "Zoom"),
            b(&[Bind::Research], "Research"),
            b(&[Bind::Clients], "Clients"),
            b(&[Bind::Map], "Back on foot"),
        ];
        let drone = gear::owns(g, Gear::Drone);
        if drone {
            hints.extend([b(&[Bind::DroneMenu], "Build menu"), b(&[Bind::Dismantle], "Dismantle"), b(&[Bind::Undo], "Undo")]);
        }
        let mut groups = one(storey_name(here), hints);
        if let Some(copier) = g.copier.as_ref().filter(|_| drone) {
            groups.push(KeyGroup { title: COPY_TITLE, hints: copy_hints(copier, &k, &b) });
        }
        return groups;
    }
    if g.all_keys {
        let carried: Vec<KeyHint> = [(Gear::Scooter, Bind::Scooter, "Scooter"), (Gear::Laptop, Bind::Laptop, "Laptop"), (Gear::CopyMachine, Bind::CopyMachine, "Copy a line"), (Gear::CompanyCar, Bind::CompanyCar, "Company car")]
            .into_iter()
            .filter(|(gear, ..)| gear::owns(g, *gear))
            .map(|(_, bind, does)| b(&[bind], does))
            .collect();
        let mut groups = vec![
            KeyGroup {
                title: "Move",
                hints: vec![
                    b(&walk, "Walk"),
                    b(&[Bind::Run], "Run"),
                    b(&[Bind::Jump], "Jump"),
                    b(&[Bind::Map], "Map"),
                ],
            },
            KeyGroup {
                title: "Build",
                hints: vec![
                    b(&[Bind::BuildMenu], "Build menu"),
                    hotbar("Hotbar"),
                    k(&["Wheel"], "Next on the hotbar"),
                    k(&["Click"], "Build, or start and end a belt"),
                    k(&["Right click"], "Put away"),
                    b(&[Bind::Rotate], "Rotate"),
                    b(&[Bind::Dismantle], "Dismantle"),
                    b(&[Bind::Undo], "Undo"),
                ],
            },
            KeyGroup {
                title: "Machines",
                hints: vec![
                    b(&[Bind::Open], "Open, or talk"),
                    b(&[Bind::Upgrade], "Upgrade"),
                    b(&[Bind::Automate], "Automate"),
                    b(&[Bind::ClearJam], "Clear a jam"),
                ],
            },
            KeyGroup {
                title: "Game",
                hints: vec![
                    b(&[Bind::Research], "Research"),
                    b(&[Bind::Clients], "Clients and gear"),
                    b(&[Bind::Glossary], "Glossary"),
                    b(&[Bind::Pause], "Pause"),
                    b(&[Bind::Slower, Bind::Faster], "Speed"),
                    b(&[Bind::Mute], "Sound on or off"),
                    b(&[Bind::Softer, Bind::Louder], "Volume"),
                    b(&[Bind::Frames], "Frame rate"),
                    k(&["Esc"], "Menu"),
                    b(&[Bind::Save], "Save"),
                    b(&[Bind::Load], "Load"),
                    b(&[Bind::GotIt], "Got it: put a card away"),
                    b(&[Bind::AskAurora], "Ask Aurora what to do"),
                    b(&[Bind::AllKeys], "Hide this list"),
                ],
            },
        ];
        if !carried.is_empty() {
            groups.insert(3, KeyGroup { title: "Gear", hints: carried });
        }
        return groups;
    }
    let all = b(&[Bind::AllKeys], "All keys");
    if g.dismantling {
        let mut hints = vec![k(&["Click"], "Remove")];
        if g.stacked() > 1 {
            hints.push(b(&[Bind::Rotate], "The other thing here"));
        }
        hints.extend([b(&[Bind::Undo], "Undo"), b(&[Bind::Dismantle], "Done"), all]);
        return one("Dismantle", hints);
    }
    if let Some(copier) = &g.copier {
        let mut hints = copy_hints(copier, &k, &b);
        hints.extend([b(&[Bind::Undo], "Undo"), all]);
        return one(COPY_TITLE, hints);
    }
    if let Some(ty) = g.hand {
        if g.run_from.is_some() {
            return one(
                "Build",
                vec![k(&["Click"], "Lay it to here"), b(&[Bind::Rotate], "Turn the other way"), k(&["Right click"], "Cancel"), all],
            );
        }
        return one(
            "Build",
            vec![
                k(&["Click"], if is_run(ty) { "Start here, click again at the end" } else { "Build" }),
                b(&[Bind::Rotate], "Rotate"),
                b(&[Bind::Undo], "Undo"),
                k(&["Right click"], "Put away"),
                all,
            ],
        );
    }
    let mut hints = Vec::new();
    if g.target.person.is_some() {
        hints.push(b(&[Bind::Open], "Talk"));
    }
    let machine = g.target.entity.and_then(|id| g.sim.state().machine(id));
    if let Some(m) = machine {
        hints.push(b(&[Bind::Open], "Open"));
        hints.push(b(&[Bind::Rotate], "Rotate"));
        if m.stall == Some(autonation_sim::StallReason::Jammed) {
            hints.push(b(&[Bind::ClearJam], "Clear the jam"));
        }
    }
    let aimed = glossary::at_hand(g).is_some();
    hints.extend([b(&[Bind::BuildMenu], "Build menu"), b(&[Bind::Dismantle], "Dismantle"), b(&[Bind::Research], "Research"), b(&[Bind::Clients], "Clients"), b(&[Bind::Glossary], if aimed { "About it" } else { "Glossary" })]);
    if guidance::can_ask(g) {
        hints.push(b(&[Bind::AskAurora], "Ask Aurora"));
    }
    hints.push(all);
    one("", hints)
}

const COPY_TITLE: &str = "Copy machine";

type Hint<'a, K> = &'a dyn Fn(&[K], &str) -> KeyHint;

/// What to do next with the copy machine.
fn copy_hints(copier: &Copier, k: Hint<&'static str>, b: Hint<Bind>) -> Vec<KeyHint> {
    match copier {
        Copier::Ready => vec![k(&["Click"], "One corner of what to copy"), b(&[Bind::CopyMachine], "Put away")],
        Copier::From(_) => vec![k(&["Click"], "The corner across from it"), k(&["Right click"], "Start over")],
        Copier::Holding(_) => vec![k(&["Click"], "Lay it"), b(&[Bind::Rotate], "Rotate"), k(&["Right click"], "Copy something else")],
    }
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
    let research = st.points;
    let w = g.sim.world();
    let cash = cash_view(w).map(|c| c.cash);
    let people = workforce(w);
    let waiting = if people.bench > 0 { format!("and {} without a post", people.bench) } else { String::new() };
    let stat = |icon, label, value: String, note: String| Stat { icon, label, value, note };
    let mut stats = vec![stat(Sign::Valuation, "Valuation", money(company_view(w).valuation), String::new())];
    if let Some(c) = cash {
        stats.push(stat(Sign::Cash, "Cash", money(c), String::new()));
    }
    if research > 0.0 {
        stats.push(stat(Sign::Model, "Research", js_num(research.floor()), "points".into()));
    }
    stats.push(stat(Sign::Shipped, "Shipped", shipped.to_string(), String::new()));
    stats.push(stat(Sign::People, "People", people.at_work.to_string(), waiting));
    if agents {
        stats.push(stat(Sign::Model, "Model", models, older));
    }
    if let Some(board) = leaderboard_view(w)
        && let Some(best) = board.bests.first()
    {
        let place = board.standings.iter().position(|s| s.ours).map_or(0, |i| i + 1);
        stats.push(stat(Sign::Valuation, "Benchmark", points(best.1), format!("number {place} of {}", board.standings.len())));
    }
    let sprint = sprint_view(w);
    let goal = next.map(|n| {
        let paying = cash.filter(|_| n.price > 0.0);
        let price = match (n.requires_model.filter(|_| !n.model_ready), paying) {
            _ if let Some(s) = &sprint => format!("After sprint {} of {}", s.of, s.of),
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
    let shop = shop::here(g);
    let charges = autonation_sim::cash::charges(g.sim.state());
    let cash = g.sim.state().company.cash;
    let bar = g.hotbar();
    let keys = g.settings.keys.clone();
    h.hotbar = bar
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let cost = s.filter(|_| charges || shop.is_some()).map(|ty| {
                let tier = g.lay_tier(ty).unwrap_or(0);
                // in a shop the client pays
                shop.map_or_else(|| (autonation_sim::cash::price_of(ty, tier), cash >= autonation_sim::cash::price_of(ty, tier)), |r| shop::price(g, r, ty, tier))
            });
            let hand = i == 0;
            Slot {
                key: Bind::slot(i).map(|b| keys.cap(b)).unwrap_or_default(),
                name: s.map(entity_name).unwrap_or(if hand { "Hand" } else { "" }).to_string(),
                icon: s.map(Icon::Type).or(hand.then_some(Icon::Sign(Sign::Hand))),
                price: cost.map(|c| money(c.0)).unwrap_or_default(),
                affordable: cost.is_none_or(|c| c.1),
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
    if !gear::at_work(g) || g.panel.is_some() {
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
    if let Some(c) = &g.target.copying {
        (h.target, h.target_tone) = (c.text.clone(), gear::tone(c));
    }
    if g.dismantling {
        h.target = dismantle_text(g);
        h.target_tone = Tone::Warn;
    }
    if let Some(c) = g.target.person.filter(|_| h.target.is_empty()).and_then(talk::character) {
        h.target = talk::prompt(c);
    }
    if let Some(ty) = g.hand {
        // a belt or line in hand is led to a machine: what that takes and supplies matters more then
        let machine = g.target.entity.is_some_and(|id| g.sim.state().machine(id).is_some());
        if !(is_run(ty) && machine) {
            h.inspector = Some(in_hand(g, ty));
            return;
        }
    }
    let Some(id) = g.target.entity else { return };
    let Some(e) = g.sim.state().entities.get(&id).cloned() else { return };
    let mut i = Inspector {
        icon: Icon::Type(e.ty()),
        title: entity_name(e.ty()).to_string(),
        tone: Tone::Plain,
        status: String::new(),
        summary: String::new(),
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
                for (what, much) in machine_io(w, id).map(|io| flows(&io, v.supplies)).unwrap_or_default() {
                    fact(&what, much);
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
                if let Some(p) = posts_view(w, id) {
                    fact("People", machine_panel::who(&p));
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

/// "an Office", "a Data mine".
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
        let key = if g.touch { "Rotate".into() } else { g.settings.keys.cap(Bind::Rotate) };
        s += &format!("  |  {key}: the other thing on this cell");
    }
    s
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
        row(format!("{}. {}", i + 1, s.name), String::new(), format!("{} points", points(s.points)), if s.ours { Tone::Good } else { Tone::Plain })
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
    let in_person = errands::on(g);
    let w = g.sim.world();
    let v = research_view(w);
    let cash = cash_view(w);
    let mut out = Vec::new();
    let short = |ok: bool| if ok { Tone::Good } else { Tone::Bad };

    let mut pitch = Vec::new();
    if let Some(p) = &v.pitch {
        pitch.push(Button {
            detail: p.locked.clone().unwrap_or_else(|| format!("{}Unlocks:\n{}", if in_person { format!("{}.\n", errands::PITCH_THERE) } else { String::new() }, p.unlocks.join("\n"))),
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
            enabled: p.affordable && !in_person,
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
            let detail = "Trains on the compute network you aim at, or the first server's".to_string();
            let label = research_def(&id).map_or("Start training run".to_string(), |r| format!("Train model {}", r.unlocks_model));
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

    let card = |u: &UpgradeView| {
        let (icon, badge, badge_tone) = match (u.status, u.points) {
            (UpgradeStatus::Owned, _) => (Some(Icon::Sign(Sign::Done)), "Owned".to_string(), Tone::Plain),
            (UpgradeStatus::Available, Some(p)) => (None, format!("{} points", js_num(p)), short(u.affordable)),
            (UpgradeStatus::Available, None) => (None, price(u.price), short(u.affordable)),
            (UpgradeStatus::Locked, _) => {
                let unknown = v.subjects.iter().find(|s| Some(s.name) == u.subject && !s.known);
                (Some(Icon::Sign(Sign::Locked)), unknown.map_or(format!("Opens at {}", u.round), |_| "Not found out yet".into()), Tone::Plain)
            }
        };
        Button {
            detail: u.summary.to_string(),
            icon,
            badge,
            badge_tone,
            enabled: u.status == UpgradeStatus::Available && u.affordable,
            ..Button::new(u.name, Command::Buy(u.id.to_string()))
        }
    };
    // what research points pay for, a subject at a time; what opens a subject is said until it is open
    let mut points = v.points.map_or(String::new(), |p| format!(" ({} points)", js_num(p.floor())));
    for s in &v.subjects {
        let mut buttons: Vec<Button> = v.upgrades.iter().filter(|u| u.subject == Some(s.name)).map(&card).collect();
        if !s.known {
            buttons = vec![Button {
                detail: format!("Opens with {}", s.when),
                icon: Some(Icon::Sign(Sign::Locked)),
                enabled: false,
                ..Button::new("Nothing to study yet", Command::ToggleResearch)
            }];
        }
        if !buttons.is_empty() {
            out.push(Section { title: format!("Research{}: {}", std::mem::take(&mut points), crate::guidance::lower(s.name)), columns: 3, buttons });
        }
    }
    let upgrades = v.upgrades.iter().filter(|u| u.subject.is_none()).map(&card).collect();
    out.push(Section { title: "Upgrades".into(), columns: 3, buttons: upgrades });

    let b = |label: &str, detail: &str, command: Command| Button { detail: detail.into(), ..Button::new(label, command) };
    if g.touch {
        // no Esc key, and no room for one more button on a phone
        out.push(Section { title: "Game".into(), columns: 3, buttons: vec![b("Menu", "Save, load, settings, or leave", Command::OpenMenu)] });
    }
    if tutorial_on {
        out.push(Section { title: "Onboarding".into(), columns: 3, buttons: vec![b("Skip tutorial", "Unlock every building now", Command::SkipTutorial)] });
    }
    out
}
