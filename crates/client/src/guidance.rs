//! What helps the player along, all through the game: what the company is asked for and what that is made of, a
//! first-time explanation for what is really new, a hint when something has stood still for a while, and Aurora's
//! help for whoever asks. It never lists what to build unasked (Ivan, 2026-12-29). The goal comes from the sim
//! (`goal_view`), and so does what Aurora knows (`objectives_view`); this words the rest and decides what to show
//! when. All of it can be put away, and turned off (`on`).

use autonation_sim::areas::{area_at, owns_area};
use autonation_sim::cash::{charges, money};
use autonation_sim::config::{AREAS, AreaDef, BuildingDef, MILESTONES, Thing, NARRATOR_VOICES, ObjectiveGoal, PRODUCTS, SPRINTS, TUTORIAL, building, product, remark_voice, stall_tip};
use autonation_sim::entities::{entity_name, item_words, slots_of, work};
use autonation_sim::goals::{GoalView, MadeView, goal_view, pins_view};
use autonation_sim::inspect::{js_num, link_unit, machine_status};
use autonation_sim::objectives::{ObjectiveView, ObjectivesView, objectives_view};
use autonation_sim::recipes::{open_recipes, recipe_of};
use autonation_sim::sprints::newest_recipes;
use autonation_sim::{ActionKind, EntityType, GameState, ItemKind, LineType, MachineType, StallReason};
use glam::Vec3;

use crate::build_menu::Category;
use crate::campus_guide;
use crate::errands;
use crate::glossary::Subject;
use crate::game::{Game, View};
use crate::hud::{KeyHint, Note};
use crate::icons::{Icon, Sign};
use crate::keys::Bind;
use crate::room;
use crate::shop;
use crate::sound::Cue;

/// Seconds between two looks at the factory.
const LOOK_SECONDS: f32 = 0.25;
/// Seconds an explanation stays when nobody puts it away.
const CARD_SECONDS: f32 = 45.0;
/// Seconds a machine is down before a hint says so: long enough to finish what one was doing.
const DOWN_SECONDS: f64 = 20.0;
/// The same for one that the player is probably still connecting.
const NEW_SECONDS: f64 = 90.0;
/// Seconds without a sale before a machine that only waits for its turn is worth a hint.
const IDLE_SECONDS: f32 = 120.0;
/// Seconds without getting any further before the card mentions that Aurora can be asked.
const STUCK_SECONDS: f32 = 180.0;

/// Whether the player wants any of this.
pub fn on(g: &Game) -> bool {
    g.settings.guidance
}

fn hint(g: &Game, bind: Bind, does: impl Into<String>) -> KeyHint {
    KeyHint { keys: vec![g.settings.keys.cap(bind)], does: does.into(), range: false }
}

/// What the guide keeps in mind between frames. None of it is saved.
#[derive(Clone, Debug, Default)]
pub struct Guide {
    /// what is asked for, and the recipes the player keeps in sight
    goal: Option<GoalView>,
    pins: Vec<MadeView>,
    /// how to get there, step by step: what Aurora knows
    list: Option<ObjectivesView>,
    /// seconds until the next look
    rest: f32,
    /// the step that comes next, and for how many seconds
    current: Option<ObjectiveGoal>,
    waited: f32,
    /// what Aurora was asked about it: nothing, for a hint, or for all of it
    asked: Asked,
    /// products shipped, and the seconds since the last one
    shipped: u64,
    idle: f32,
    lesson: Option<Note>,
    hint: Option<Note>,
    /// the card on screen and how long it has been there
    shown: Option<(String, f32)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Asked {
    #[default]
    Nothing,
    Hint,
    Step,
}

// ------------------------------------------------------------------ the goal

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Done,
    Now,
    Later,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Objective {
    pub text: String,
    pub mark: Mark,
}

/// The card with what there is to do: the goal of the sprint, or a shop's brief.
#[derive(Clone, Debug, PartialEq)]
pub struct Objectives {
    pub round: String,
    pub done: usize,
    pub total: usize,
    pub lines: Vec<Objective>,
    /// what is worth knowing about the one marked `Now`
    pub how: String,
    /// how much of what it counts or costs is there ("7 / 20"), and as a share
    pub progress: Option<(String, f32)>,
    pub keys: Vec<KeyHint>,
    /// numbers under the list: what, and how much
    pub facts: Vec<(String, String)>,
}

pub(crate) fn objectives(g: &Game) -> Option<Objectives> {
    let v = g.guide.goal.as_ref().filter(|_| on(g))?;
    let also = v.also.iter().map(|a| Objective { text: a.clone(), mark: Mark::Later });
    let lines = std::iter::once(Objective { text: v.text.clone(), mark: Mark::Now }).chain(also).collect();
    let basics = basics(g);
    let made = v.made.as_ref().map(|m| format!("{}.", m.words()));
    let how: Vec<String> = made.into_iter().chain(v.rule.map(String::from)).chain(basics.as_ref().map(|b| b.0.to_string())).collect();
    let mut how = how;
    // the pitch is all that is left, or nearly
    if v.sprint.is_none() && v.price.is_some() {
        how.extend(errands::who_has(g, ObjectiveGoal::Pitch).map(String::from));
    }
    let mut facts = Vec::new();
    if !v.new.is_empty() {
        facts.push(("New".to_string(), v.new.join(", ")));
    }
    facts.extend(g.guide.pins.iter().map(|m| ("Pinned".to_string(), m.words())));
    let keys = match basics {
        Some((_, keys)) => keys,
        None if g.guide.waited >= STUCK_SECONDS && g.guide.asked == Asked::Nothing && !short_of_cash(g) => vec![ask_hint(g, "Ask Aurora")],
        None => Vec::new(),
    };
    let st = g.sim.state();
    let (name, done) = match v.sprint {
        Some(s) => (s.def.name, v.number - 1),
        None if !st.tutorial.done => ("First steps", v.number - 1),
        None if st.milestones_reached.len() == MILESTONES.len() => ("The benchmark", v.number - 1),
        None => ("The pitch", v.number),
    };
    Some(Objectives { round: format!("{}: {name}", v.round), done, total: v.of, lines, how: how.join("\n"), progress: progress(g, v), keys, facts })
}

fn progress(g: &Game, v: &GoalView) -> Option<(String, f32)> {
    if let Some((there, all)) = v.count {
        return Some((format!("{there} / {all}"), there as f32 / all as f32));
    }
    let (cash, price) = (g.sim.state().company.cash, v.price?);
    Some((format!("{} / {}", money(cash.min(price)), money(price)), if price > 0.0 { (cash / price).min(1.0) as f32 } else { 1.0 }))
}

/// How things are done, taught once, with the first room: building, belts and hiring. After that the player knows.
fn basics(g: &Game) -> Option<(&'static str, Vec<KeyHint>)> {
    let t = &g.sim.state().tutorial;
    let o = g.guide.list.as_ref().filter(|_| !t.done && t.step == 0)?.current()?;
    let text = match o.goal {
        ObjectiveGoal::Stand { .. } => "To build, take something in hand and click on the floor where it goes.",
        ObjectiveGoal::Feed { .. } => "Belts carry things from an output port, the yellow ones, to an input port of whoever needs them.",
        ObjectiveGoal::Hire { .. } if let Some(who) = errands::who_has(g, o.goal) => return Some((who, Vec::new())),
        ObjectiveGoal::Hire { .. } => "A room only works with somebody in it. Point at it and open its panel to hire them.",
        _ => return None,
    };
    Some((text, keys_for(g, o.goal)))
}

fn short_of_cash(g: &Game) -> bool {
    let price = g.guide.list.as_ref().and_then(|l| l.current()).and_then(|o| o.price);
    price.is_some_and(|p| g.sim.state().company.cash < p)
}

fn ask_hint(g: &Game, does: &str) -> KeyHint {
    if g.touch { KeyHint { keys: vec!["Tap here".into()], does: does.into(), range: false } } else { hint(g, Bind::AskAurora, does) }
}

/// The keys that an objective is done with. By touch the buttons on screen say it.
fn keys_for(g: &Game, goal: ObjectiveGoal) -> Vec<KeyHint> {
    if g.touch {
        return Vec::new();
    }
    let take = |ty: EntityType| match g.hotbar().iter().position(|s| *s == Some(ty)) {
        _ if g.hand == Some(ty) => KeyHint { keys: vec!["Click".into()], does: if crate::game::is_run(ty) { "Its start, then its end" } else { "Build it" }.into(), range: false },
        Some(slot) if slot > 0 && let Some(bind) = Bind::slot(slot) => hint(g, bind, format!("Take {} in hand", a(entity_name(ty)))),
        _ => hint(g, Bind::BuildMenu, "Build menu"),
    };
    match goal {
        // nothing to press: somebody in town has it
        ObjectiveGoal::Hire { building, .. } if has(g, building) && errands::who_has(g, goal).is_some() => Vec::new(),
        ObjectiveGoal::Pitch if errands::on(g) => Vec::new(),
        ObjectiveGoal::Own { .. } | ObjectiveGoal::Train { .. } | ObjectiveGoal::Pitch => vec![hint(g, Bind::Research, "Research")],
        ObjectiveGoal::Stand { building, .. } | ObjectiveGoal::StandIn { building, .. } | ObjectiveGoal::Run { building, .. } => vec![take(building.into())],
        ObjectiveGoal::Hire { building, .. } if !has(g, building) => vec![take(building.into())],
        ObjectiveGoal::Hire { .. } | ObjectiveGoal::Nobody { .. } => vec![hint(g, Bind::Open, "Open its panel")],
        ObjectiveGoal::Feed { .. } => vec![take(EntityType::Belt)],
        ObjectiveGoal::Power { .. } | ObjectiveGoal::PowerFor { .. } => vec![take(LineType::PowerLine.into())],
        ObjectiveGoal::Compute { .. } => vec![take(LineType::ComputeLine.into())],
        ObjectiveGoal::Make { .. } | ObjectiveGoal::Score { .. } | ObjectiveGoal::Sprint | ObjectiveGoal::Ship => Vec::new(),
    }
}

fn has(g: &Game, ty: MachineType) -> bool {
    g.sim.state().entities.values().any(|e| e.ty() == ty.into())
}

/// "an office", "a data mine", "an AI lab".
fn a(name: &str) -> String {
    // "AI lab", "R&D lab" and the name of a product stay as they are
    let rest = name.starts_with("Copilot") || name.chars().nth(1).is_some_and(|c| c.is_uppercase() || c == '&');
    let name = if rest { name.to_string() } else { name[..1].to_lowercase() + &name[1..] };
    let vowel = name.to_lowercase().starts_with(['a', 'e', 'i', 'o']) || name.starts_with("R&");
    format!("{} {name}", if vowel { "an" } else { "a" })
}

fn the(name: &str) -> String {
    a(name).replacen("an ", "the ", 1).replacen("a ", "the ", 1)
}

// ------------------------------------------------------------------ cards

fn seen(st: &GameState, tip: &str) -> bool {
    st.tutorial.tips_seen.iter().any(|t| t == tip)
}

/// The card to show now, one at a time: what is being built, then who speaks, then what is new, then what is wrong.
pub(crate) fn card(g: &Game) -> Option<Note> {
    let mut n = pick(g)?;
    if !n.tip.is_empty() {
        let got_it = if g.touch { KeyHint { keys: vec!["Tap".into()], does: "Got it".into(), range: false } } else { hint(g, Bind::GotIt, "Got it") };
        n.keys.push(got_it);
    }
    Some(n)
}

fn pick(g: &Game) -> Option<Note> {
    let said = g.said.as_ref().and_then(|(e, _)| {
        let speaker = e.speaker.clone()?;
        Some(Note { title: "Message".into(), speaker, says: e.text.clone(), tip: SAID.into(), ..Note::default() })
    });
    if !on(g) {
        return said;
    }
    answer(g).or_else(|| chapter(g)).or_else(|| link_in_hand(g)).or(said).or_else(|| g.guide.lesson.clone()).or_else(|| g.guide.hint.clone())
}

/// Tips that are put away for now, not for good.
const SAID: &str = "said";
const ASKED: &str = "asked";

/// The narrator's introduction to an onboarding step.
fn chapter(g: &Game) -> Option<Note> {
    let t = &g.sim.state().tutorial;
    let tip = format!("step:{}", t.step);
    let says = TUTORIAL.get(t.step).filter(|_| !t.done && !seen(g.sim.state(), &tip))?.narration;
    Some(Note { title: "Onboarding".into(), speaker: NARRATOR_VOICES[says.voice].into(), says: says.text.into(), tip, ..Note::default() })
}

/// The first time a link is in hand: what it is for.
fn link_in_hand(g: &Game) -> Option<Note> {
    let ty = g.hand?.machine()?;
    let link = building(ty).link.as_ref()?;
    let st = g.sim.state();
    let tip = format!("link:{}", ty.key());
    if seen(st, &tip) || st.entities.values().any(|e| e.ty() == ty.into()) {
        return None;
    }
    let text = match ty {
        MachineType::BeltLift => "Place it where the belt ends. Its other end appears on the floor above or below, and can be turned to face the next belt.",
        MachineType::BeltBridge => "Place it at the wall, at the end of a belt. Its other end appears at the wall across the gap.",
        MachineType::PowerRiser => "It joins the power lines of two floors. Its other end appears above or below: run a power line to both.",
        MachineType::ComputeRiser => "It joins the compute lines of two floors. Its other end appears above or below: run a compute line to both.",
        MachineType::PowerTrunk => "It takes power to another building. Place it at a wall that faces one, and run a power line to both ends.",
        MachineType::ComputeTrunk => "It takes compute to another building. Place it at a wall that faces one, and run a compute line to both ends.",
        _ => return None,
    };
    let carries = format!("It carries up to {} {}, less than what you connect to it.", js_num(link.tiers[0].capacity), link_unit(link).key());
    Some(Note { title: format!("New: {}", building(ty).name), icon: Some(Icon::Type(ty.into())), text: format!("{text} {carries}"), tip, ..Note::default() })
}

/// What is new and not yet explained: an area, recipes or a product.
fn lesson(g: &mut Game) -> Option<Note> {
    if shop::here(g).is_some() {
        // the campus can wait outside
        return shop::lesson(g);
    }
    unvisited(g).map(area_lesson).or_else(|| concept_lesson(g)).or_else(|| recipe_lesson(g)).or_else(|| product_lesson(g))
}

/// Recipes that a sprint has just opened, and the building that has them: its panel doesn't show them before, so
/// nobody would know. Not for recipes in use already, nor when all they make is products: `product_lesson` says it.
fn recipe_lesson(g: &Game) -> Option<Note> {
    let st = g.sim.state();
    let (sprint, all) = newest_recipes(st)?;
    let ty = all.first()?.0;
    let new: Vec<_> = all.into_iter().filter(|r| r.0 == ty).map(|r| r.1).collect();
    let tip = format!("recipes:{}", sprint.id);
    let in_use = |id: &str| st.entities.values().filter_map(|e| e.as_machine()).any(|m| m.ty == ty && recipe_of(m).is_some_and(|r| r.id == id));
    let explained = new.iter().all(|r| r.work.output.and_then(product).is_some());
    if seen(st, &tip) || explained || new.iter().any(|r| in_use(r.id)) {
        return None;
    }
    let names: Vec<_> = new.iter().map(|r| r.name.to_string()).collect();
    // a product gets a card of its own, right after this one
    let does: Vec<_> = new.iter().filter(|r| r.work.output.and_then(product).is_none()).map(|r| format!("{}: {}", r.name, r.work.summary)).collect();
    let (title, one) = if new.len() == 1 { ("New recipe", "it") } else { ("New recipes", "one") };
    Some(Note {
        title: format!("{title}: {}", and(&names)),
        icon: Some(Icon::Type(ty.into())),
        text: format!("For {}. Choose {one} in its panel.\n{}", the(building(ty).name), does.join("\n")),
        tip,
        ..Note::default()
    })
}

/// Something waits in the Clients window.
fn client_news(g: &mut Game) -> Option<Note> {
    if !g.sim.state().tutorial.done || shop::here(g).is_some() {
        return None;
    }
    let told = g.sim.state().tutorial.tips_seen.clone();
    let mut note = crate::clients::news(g, |tip| told.iter().any(|t| t == tip))?;
    let in_town = errands::on(g) && note.tip.starts_with("order:");
    if !g.touch && !in_town {
        note.keys.push(hint(g, Bind::Clients, "Clients"));
    }
    Some(note)
}

/// The area just bought, until they have been there.
fn unvisited(g: &Game) -> Option<&'static AreaDef> {
    let st = g.sim.state();
    let new = |a: &&AreaDef| a.for_sale && owns_area(st, a) && !seen(st, &way_key(a));
    if charges(st) && st.campus { AREAS.iter().find(new) } else { None }
}

/// Something that works in a way nothing before it did. Whatever is only one more building has no card.
struct Concept {
    id: &'static str,
    title: &'static str,
    icon: Icon,
    text: &'static str,
    /// the window it happens in, if it has one
    key: Option<(Bind, &'static str)>,
    /// it is there to be used, and hasn't been yet
    new: fn(&Game) -> bool,
}

const CONCEPTS: &[Concept] = &[
    Concept {
        id: "research",
        title: "New: Research",
        icon: Icon::Type(EntityType::Machine(MachineType::Lab)),
        text: "Papers become research points, and points buy whatever makes the whole line better. The Research window shows what there is to buy.",
        key: Some((Bind::Research, "Research")),
        new: |g| can_build(g, MachineType::Lab) && !has(g, MachineType::Lab) && g.sim.state().points == 0.0,
    },
    Concept {
        id: "power",
        title: "New: Power",
        icon: Icon::Sign(Sign::Power),
        text: "Some machines run on power. A generator makes it out of coal, and power lines carry it from port to port. Everything on the same line shares what there is.",
        key: None,
        new: |g| can_build(g, MachineType::Generator) && !has(g, MachineType::Generator) && !has(g, MachineType::TurbineHall),
    },
    Concept {
        id: "compute",
        title: "New: Compute",
        icon: Icon::Sign(Sign::Compute),
        text: "AI thinks in tokens. A server turns power into compute, and compute lines carry it to whoever has to think.",
        key: None,
        new: |g| has(g, MachineType::Generator) && !has(g, MachineType::Server) && !has(g, MachineType::GpuHall),
    },
    Concept {
        id: "automate",
        title: "New: Automating",
        icon: Icon::Type(EntityType::Machine(MachineType::CopilotDesk)),
        text: "A room where people work can be handed to AI, in its own panel. It keeps its place and its belts, and from then on it needs power and compute. There is no way back.",
        key: Some((Bind::Open, "Open a room's panel")),
        new: |g| can_build(g, MachineType::CopilotDesk) && !has(g, MachineType::CopilotDesk) && !has(g, MachineType::Coder),
    },
    Concept {
        id: "training",
        title: "New: Training",
        icon: Icon::Sign(Sign::Model),
        text: "A better model has to be trained. The run takes a share of a server's compute until it is over, and then every agent can use it.",
        key: Some((Bind::Research, "Research")),
        new: |g| {
            let st = g.sim.state();
            st.milestones_reached.len() >= 2 && st.unlocked_models.len() == 1 && st.training.is_none() && g.guide.goal.as_ref().is_some_and(|v| v.sprint.is_none())
        },
    },
];

fn concept_key(c: &Concept) -> String {
    format!("concept:{}", c.id)
}

fn can_build(g: &Game, ty: MachineType) -> bool {
    autonation_sim::tutorial::is_unlocked(g.sim.state(), ty.into())
}

fn concept_lesson(g: &Game) -> Option<Note> {
    let st = g.sim.state();
    let c = CONCEPTS.iter().filter(|_| st.campaign && st.tutorial.done).find(|c| (c.new)(g) && !seen(st, &concept_key(c)))?;
    let keys = c.key.filter(|_| !g.touch).map(|(bind, does)| hint(g, bind, does)).into_iter().collect();
    Some(Note { title: c.title.into(), icon: Some(c.icon), text: c.text.into(), tip: concept_key(c), keys, ..Note::default() })
}

/// Mark every area, concept, product and recipe as explained: for games that start with all of them.
pub fn explain_all(st: &mut GameState) {
    let areas = AREAS.iter().map(way_key);
    let products = PRODUCTS.iter().map(|p| format!("product:{}", p.kind.key()));
    let concepts = CONCEPTS.iter().map(|c| concept_key(c));
    let recipes = SPRINTS.iter().map(|s| format!("recipes:{}", s.id));
    let all: Vec<String> = areas.chain(products).chain(concepts).chain(recipes).collect();
    for tip in all {
        if !st.tutorial.tips_seen.contains(&tip) {
            st.tutorial.tips_seen.push(tip);
        }
    }
}

fn way_key(a: &AreaDef) -> String {
    format!("way:{}", a.id)
}

fn area_lesson(a: &AreaDef) -> Note {
    Note { title: format!("New: {}", a.name), text: campus_guide::way_to(a.id).into(), tip: way_key(a), ..Note::default() }
}

/// A product that can be made by now, until the first one is sold.
fn product_lesson(g: &mut Game) -> Option<Note> {
    // the first one is what the onboarding is about
    if !g.sim.state().campaign || !g.sim.state().tutorial.done {
        return None;
    }
    let open = g.sim.buildable_types();
    let st = g.sim.state();
    PRODUCTS.iter().find_map(|p| {
        let tip = format!("product:{}", p.kind.key());
        let makes = |def: &BuildingDef| def.output == Some(p.kind) || def.sells == Some(p.kind);
        let (maker, set_to) = open.iter().filter_map(|t| t.machine()).find_map(|m| match building(m) {
            def if def.recipes.is_empty() => makes(def).then_some((def, "")),
            _ => {
                let all = open_recipes(st, m).enumerate().find(|(_, r)| makes(&r.work));
                all.map(|(i, r)| (&r.work, if i == 0 { "" } else { r.name }))
            }
        })?;
        if seen(st, &tip) || st.stats.products_of(p.kind) > 0 {
            return None;
        }
        let about = match p.kind {
            ItemKind::Feature => "What the company sells, to begin with. A client asked for it, in more or less these words.",
            ItemKind::AiFeature => "A feature with AI in it. It does what it did before, and now it also has a sparkle.",
            ItemKind::App => "AI features that talk to other tools, behind one icon.",
            ItemKind::Platform => "Apps that share a login, with a report that says they are good.",
            ItemKind::AgentSuite => "A platform that uses itself. Customers only have to pay for it.",
            ItemKind::Company => "The whole range, sold as one thing. It ships from the boardroom, without a shipping dock.",
            _ => return None,
        };
        let needs: Vec<String> = slots_of(maker).iter().map(|s| format!("{} {}", js_num(s.per_cycle), lower(item_words(s.kind)))).collect();
        let worth = product(p.kind).filter(|p| p.value > 1.0).map(|p| format!(" It sells for as much as {} features.", js_num(p.value))).unwrap_or_default();
        Some(Note {
            title: format!("New product: {}", item_words(p.kind)),
            icon: Some(Icon::Item(p.kind)),
            text: format!("{about} Made in {} from {}.{worth}", if set_to.is_empty() { a(maker.name) } else { format!("{} set to {set_to}", a(maker.name)) }, and(&needs)),
            tip,
            ..Note::default()
        })
    })
}

/// "AI features" stays, "Code blocks" becomes "code blocks".
pub(crate) fn lower(words: &str) -> String {
    a(words).split_once(' ').map(|(_, w)| w.to_string()).unwrap_or_default()
}

pub(crate) fn and(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

// ------------------------------------------------------------------ hints

/// The building an objective is about.
fn about(goal: ObjectiveGoal) -> Option<MachineType> {
    match goal {
        ObjectiveGoal::Stand { building, .. } | ObjectiveGoal::StandIn { building, .. } | ObjectiveGoal::Power { building } | ObjectiveGoal::Compute { building } => Some(building),
        ObjectiveGoal::Feed { to, .. } => Some(to),
        _ => None,
    }
}

/// Something that needs the player: a machine that is down, or, when nothing sells any more, the first one that
/// stopped. One that is still being connected gets more time.
fn stalled(g: &mut Game) -> Option<Note> {
    let ahead: Vec<MachineType> = g.guide.list.iter().flat_map(|l| &l.all).filter(|o| !o.done).filter_map(|o| about(o.goal)).collect();
    let idle = g.guide.idle >= IDLE_SECONDS && g.sim.state().stats.shipped > 0;
    let st = g.sim.state();
    let candidates = st.entities.values().filter_map(|e| e.as_machine());
    let (_, _, id) = candidates
        .filter_map(|m| {
            let reason = m.stall?;
            let down = matches!(reason, StallReason::Jammed | StallReason::NoPower | StallReason::NoCompute);
            let ticks = m.stall_ticks.unwrap_or(0);
            // a full belt is a source's normal life
            let normal = building(m.ty).input.is_none() && reason == StallReason::Blocked;
            let seconds = if ahead.contains(&m.ty) { NEW_SECONDS } else { DOWN_SECONDS };
            let due = ticks as f64 >= seconds * autonation_sim::config::TICKS_PER_SECOND as f64;
            (due && (down || idle && !normal) && !seen(st, reason.key())).then_some((down, ticks, m.id))
        })
        .max()?;
    let (ty, reason, at) = st.machine(id).map(|m| (m.ty, m.stall, (m.x, m.y)))?;
    let reason = reason?;
    let status = machine_status(g.sim.world(), id).filter(|s| s.alert)?;
    let place = area_at(at.0, at.1).filter(|_| g.sim.state().campus).map(|a| format!(" in the {}", lower(a.name))).unwrap_or_default();
    let title = if idle { "Nothing has been sold for a while" } else { "Something has stopped" };
    let name = building(ty).name;
    // its own words when they say more than what is wrong
    // some advice opens with what the status has just said
    let tip = stall_tip(reason);
    let tip = if reason == StallReason::NoStaff { errands::who_has(g, ObjectiveGoal::Hire { building: ty, recipe: None, count: 1 }).unwrap_or(tip) } else { tip };
    let advice = tip.split_once(". ").filter(|(what, _)| status.message.starts_with(what)).map_or(tip, |(_, rest)| rest);
    let text = format!("The {}{place}: {} {advice}", lower(name), status.message);
    Some(Note { title: title.into(), icon: Some(Icon::Type(ty.into())), text, tip: reason.key().into(), ..Note::default() })
}

// ------------------------------------------------------------------ asking Aurora

/// There is somebody to ask, and something to ask about.
pub(crate) fn can_ask(g: &Game) -> bool {
    on(g) && g.guide.goal.is_some() && shop::here(g).is_none()
}

/// Ask her: first for a hint, then for the exact step. A third time puts it away.
pub(crate) fn ask(g: &mut Game) {
    if can_ask(g) {
        g.guide.asked = match g.guide.asked {
            Asked::Nothing => Asked::Hint,
            Asked::Hint => Asked::Step,
            Asked::Step => Asked::Nothing,
        };
    }
}

/// What she answers about the next step.
fn answer(g: &Game) -> Option<Note> {
    let asked = Some(g.guide.asked).filter(|a| *a != Asked::Nothing && shop::here(g).is_none())?;
    let st = g.sim.state();
    let voice = match TUTORIAL.get(st.tutorial.step) {
        Some(step) if !st.tutorial.done => step.narration.voice,
        _ => remark_voice(st.milestones_reached.len()),
    };
    let mut n = Note { title: "You asked".into(), speaker: NARRATOR_VOICES[voice].into(), tip: ASKED.into(), ..Note::default() };
    match g.guide.list.as_ref()?.current() {
        None => n.says = "It's all there already. Give them a moment.".into(),
        Some(o) if short_of_cash(g) => n.says = format!("{}. It costs {}, though, so let the line earn it first.", o.text, money(o.price.unwrap_or(0.0))),
        Some(o) if asked == Asked::Hint => {
            n.says = match errands::who_has(g, o.goal) {
                Some(who) if o.goal == ObjectiveGoal::Pitch => who.into(),
                _ => missing(o),
            };
            n.keys.push(ask_hint(g, "Tell me exactly"));
        }
        Some(o) => {
            let way = errands::way(g, o.goal);
            n.says = format!("{}. {}", o.text, way.as_ref().unwrap_or(&o.how));
            // in town there is nothing to click
            n.text = if way.is_some() { String::new() } else { steps(g, o).unwrap_or_default() };
            n.keys = keys_for(g, o.goal);
        }
    }
    if voice == 0 {
        // she hasn't found the small letters yet
        n.says = n.says.to_uppercase();
    }
    Some(n)
}

/// What is missing for the next step, without saying what to do about it.
fn missing(o: &ObjectiveView) -> String {
    let name = |b: MachineType| lower(building(b).name);
    let recipe = |b: MachineType, id: &str| building(b).recipes.iter().find(|r| r.id == id).map(|r| r.name.to_lowercase()).unwrap_or_default();
    match o.goal {
        ObjectiveGoal::Stand { building: b, count } if count > 1 => format!("One {} won't be enough for this.", name(b)),
        ObjectiveGoal::Stand { building: b, .. } => format!("We don't have {} yet. {}", a(building(b).name), building(b).summary),
        ObjectiveGoal::StandIn { building: b, area } => {
            let place = AREAS.iter().find(|a| a.id == area).map_or(String::new(), |a| the(a.name));
            format!("There is no {} in {place} yet.", name(b))
        }
        ObjectiveGoal::Run { building: b, recipe: id } => format!("{} can do more than one thing, and nobody has chosen \"{}\" yet.", capital(&a(building(b).name)), recipe(b, id)),
        ObjectiveGoal::Hire { building: b, recipe: Some(id), count } if count > 1 => format!("One {} on \"{}\" isn't enough. We need {count}, with somebody in each.", name(b), recipe(b, id)),
        ObjectiveGoal::Hire { building: b, .. } => format!("I can see {}, but there's nobody in it.", a(building(b).name)),
        ObjectiveGoal::Nobody { building: b } => format!("Somebody still works in {}. They seem happy. It's in the way.", a(building(b).name)),
        ObjectiveGoal::Feed { item, to } => format!("{} would like some {}, but nothing has arrived yet.", capital(&the(building(to).name)), lower(item_words(item))),
        ObjectiveGoal::Power { building: b } | ObjectiveGoal::PowerFor { building: b, .. } => format!("{} has no power. I can't see a thing in there.", capital(&the(building(b).name))),
        ObjectiveGoal::Compute { building: b } => format!("{} can't think. No compute gets there.", capital(&the(building(b).name))),
        ObjectiveGoal::Make { item, .. } => format!("Nobody has made any {} yet.", lower(item_words(item))),
        ObjectiveGoal::Own { upgrade } => {
            let name = autonation_sim::config::upgrade_def(upgrade).map_or("", |u| u.name);
            format!("Have a look in Research. I'd start with \"{name}\".")
        }
        ObjectiveGoal::Train { model } => format!("Model {model} doesn't exist yet. It would like to."),
        ObjectiveGoal::Score { .. } | ObjectiveGoal::Sprint | ObjectiveGoal::Ship | ObjectiveGoal::Pitch => o.how.clone(),
    }
}

fn capital(text: &str) -> String {
    text[..1].to_uppercase() + &text[1..]
}

/// How a step is done, click by click.
fn steps(g: &Game, o: &ObjectiveView) -> Option<String> {
    let st = g.sim.state();
    let wire = |what: &str, from: &str, to: MachineType| {
        format!("Take a {what} line in hand. Click the {what} port of {from}, or a {what} line that already has some, then the {what} port of {}.", the(building(to).name))
    };
    let text = match o.goal {
        ObjectiveGoal::Own { upgrade } => {
            let name = autonation_sim::config::upgrade_def(upgrade)?.name;
            format!("Open Research and look for {name}. You have the cash for it.")
        }
        ObjectiveGoal::Pitch => "Open Research: the pitch is at the top, and everything it asks for is there.".into(),
        ObjectiveGoal::Train { .. } if st.training.is_none() => "Open Research: the training run is at the top. It needs a server with power.".into(),
        ObjectiveGoal::Stand { building: b, .. } | ObjectiveGoal::StandIn { building: b, .. } => {
            format!("Open the build menu and look under {}. Take {} in hand, point at free floor and click. It can be turned first.", Category::of(b.into()).title(), the(building(b).name))
        }
        ObjectiveGoal::Run { building: b, recipe } => {
            let name = building(b).recipes.iter().find(|r| r.id == recipe)?.name;
            format!("Build {}, or use one you have. Open its panel and choose {name}. Whatever is inside it is thrown out.", a(building(b).name))
        }
        ObjectiveGoal::Hire { building: b, .. } => {
            format!("Point at {}, open its panel and hire somebody. They are paid once and start at once.", the(building(b).name))
        }
        ObjectiveGoal::Nobody { building: b } => {
            let name = building(b).name;
            format!("Point at a {} and open its panel: Automate puts an agent in its place, where it stands. Dismantle the ones you don't need. Whoever worked there waits for another post.", lower(name))
        }
        ObjectiveGoal::Feed { item, to } => {
            let from = source_of(g, item).map(|(m, port)| format!("{port} of {}", the(building(m).name)))?;
            format!("Take a belt in hand. Click {from}, then an input port of {}. The belt finds its way round what stands between.", the(building(to).name))
        }
        ObjectiveGoal::Power { building } | ObjectiveGoal::PowerFor { building, .. } => wire("power", "a generator", building),
        ObjectiveGoal::Compute { building } => wire("compute", "a server", building),
        ObjectiveGoal::Train { .. } | ObjectiveGoal::Make { .. } | ObjectiveGoal::Score { .. } | ObjectiveGoal::Sprint | ObjectiveGoal::Ship => return None,
    };
    Some(text)
}

/// A building of ours that an item comes out of, and by which port.
fn source_of(g: &Game, item: ItemKind) -> Option<(MachineType, &'static str)> {
    g.sim.state().entities.values().filter_map(|e| e.as_machine()).map(|m| (m.ty, work(m))).find_map(|(ty, b)| {
        (b.output == Some(item)).then_some((ty, "an output port"))
    })
}

// ------------------------------------------------------------------ frame by frame

/// Keep up with the player: at the end of every frame.
pub(crate) fn follow(g: &mut Game, dt: f32, acted: bool) {
    if !on(g) {
        // nobody is held back by what they can't see
        if !g.sim.state().tutorial.done {
            g.queue(ActionKind::SkipTutorial);
        }
        g.guide = Guide::default();
        return;
    }
    let playing = g.speed > 0 && !g.frozen;
    if playing {
        g.guide.waited += dt;
        g.guide.idle += dt;
    }
    let shipped = g.sim.state().stats.shipped;
    if shipped != g.guide.shipped {
        (g.guide.shipped, g.guide.idle) = (shipped, 0.0);
    }
    visited(g);
    g.guide.rest -= dt;
    if g.guide.rest <= 0.0 || acted {
        g.guide.rest = LOOK_SECONDS;
        look(g);
    }
    let card = pick(g).map(|n| n.tip).filter(|t| t != SAID && t != ASKED);
    let on_screen = playing && g.panel.is_none();
    g.guide.shown = match (card, g.guide.shown.take()) {
        (Some(tip), Some((was, t))) if tip == was => Some((tip, if on_screen { t + dt } else { t })),
        (Some(tip), _) => Some((tip, 0.0)),
        (None, _) => None,
    };
    // An explanation leaves by itself; a hint stays for as long as it is true.
    if let Some((tip, t)) = &g.guide.shown
        && *t >= CARD_SECONDS
        && g.guide.hint.as_ref().is_none_or(|h| h.tip != *tip)
    {
        let tip = tip.clone();
        put_away(g, tip);
    }
}

fn look(g: &mut Game) {
    let list = objectives_view(g.sim.world());
    let goal = goal_view(g.sim.world());
    g.guide.pins = pins_view(g.sim.world());
    let about = |v: &Option<GoalView>| v.as_ref().and_then(|v| v.made.as_ref()).map(|m| m.item);
    if about(&goal) != about(&g.guide.goal) && let Some(item) = about(&goal) {
        // the glossary opens on what is wanted, until the player reads something else
        g.reading = Some(Subject::Thing(Thing::Item(item)));
    }
    let at = |v: &Option<GoalView>| v.as_ref().map(|v| (v.round, v.number, v.sprint.is_some()));
    if g.guide.goal.is_some() && at(&goal) != at(&g.guide.goal) {
        g.sound.play(Cue::StepDone, None);
    }
    g.guide.goal = goal;
    let current = list.as_ref().and_then(ObjectivesView::current).map(|o| o.goal);
    if current != g.guide.current {
        (g.guide.current, g.guide.waited, g.guide.asked) = (current, 0.0, Asked::Nothing);
    }
    g.guide.list = list;
    g.guide.lesson = lesson(g);
    // what is broken comes before an invitation
    g.guide.hint = stalled(g).or_else(|| shop::asking(g)).or_else(|| client_news(g));
}

/// The player stands in the area they just bought: no need to say where it is.
fn visited(g: &mut Game) {
    let Some(a) = unvisited(g).filter(|_| g.view == View::Walk) else { return };
    let feet = g.player.feet;
    let there = match room::room_at(feet + Vec3::Y) {
        Some(i) => room::campus().rooms[i].area.id == a.id,
        None => crate::place::cell_at(feet).and_then(|(x, y)| area_at(x, y)).is_some_and(|at| at.id == a.id),
    };
    if there {
        g.queue(ActionKind::DismissTip { tip: way_key(a) });
    }
}

/// "Got it": the card on screen has been read.
pub(crate) fn got_it(g: &mut Game) {
    if let Some(n) = pick(g) {
        // the narrator's remark at the start of a step is that same text
        if g.said.as_ref().is_some_and(|(e, _)| n.tip == SAID || e.text == n.says) {
            g.said = None;
        }
        put_away(g, n.tip);
    }
}

fn put_away(g: &mut Game, tip: String) {
    match tip.as_str() {
        SAID => {}
        ASKED => g.guide.asked = Asked::Nothing,
        _ => g.queue(ActionKind::DismissTip { tip }),
    }
}
