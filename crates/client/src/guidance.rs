//! What helps the player along, all through the game: the objectives of the round, a first-time explanation for
//! each product, area, link and quirk, and a hint when something has stood still for a while. What there is to
//! do and how far it is comes from the sim (`objectives_view`); this words the rest and decides what to show
//! when. All of it can be put away, and turned off (`on`).

use autonation_sim::areas::{area_at, owns_area};
use autonation_sim::cash::{charges, money};
use autonation_sim::config::{AREAS, AreaDef, BuildingDef, MODELS, NARRATOR_VOICES, ObjectiveGoal, PRODUCTS, PortKind, Quirk, TUTORIAL, building, product, stall_tip};
use autonation_sim::entities::{entity_name, item_words, slots_of, work};
use autonation_sim::inspect::{js_num, known_quirk, link_unit, machine_status};
use autonation_sim::objectives::{ObjectiveView, ObjectivesView, objectives_view};
use autonation_sim::recipes::open_recipes;
use autonation_sim::{ActionKind, EntityType, GameState, ItemKind, LineType, MachineType, StallReason};
use glam::Vec3;

use crate::build_menu::Category;
use crate::campus_guide;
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
/// Seconds without a sale before a machine that only waits for its turn is worth a hint.
const IDLE_SECONDS: f32 = 120.0;
/// Seconds at one objective before the hint says how it is done, step by step.
const STUCK_SECONDS: f32 = 180.0;
/// Objectives shown at once: the last one done, the one to do now, and what comes after.
const LINES: usize = 4;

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
    list: Option<ObjectivesView>,
    /// seconds until the next look
    rest: f32,
    /// the objective being worked on, and for how many seconds
    current: Option<ObjectiveGoal>,
    waited: f32,
    /// its step-by-step help was put away
    helped: bool,
    /// products shipped, and the seconds since the last one
    shipped: u64,
    idle: f32,
    lesson: Option<Note>,
    hint: Option<Note>,
    /// the card on screen and how long it has been there
    shown: Option<(String, f32)>,
}

// ------------------------------------------------------------------ objectives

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

/// The objectives card.
#[derive(Clone, Debug, PartialEq)]
pub struct Objectives {
    pub round: String,
    pub done: usize,
    pub total: usize,
    pub lines: Vec<Objective>,
    /// how to do the one marked `Now`
    pub how: String,
    /// how much of what it counts or costs is there ("7 / 20"), and as a share
    pub progress: Option<(String, f32)>,
    pub keys: Vec<KeyHint>,
    /// numbers under the list: what, and how much
    pub facts: Vec<(String, String)>,
}

pub(crate) fn objectives(g: &Game) -> Option<Objectives> {
    let list = g.guide.list.as_ref().filter(|_| on(g))?;
    let now = list.current();
    let at = list.all.iter().position(|o| !o.done)?;
    // what is done further down the list is only counted
    let before = list.all[..at].last().into_iter();
    let after = list.all[at..].iter().filter(|o| !o.done);
    let lines = before
        .chain(after)
        .take(LINES)
        .map(|o| Objective { text: o.text.clone(), mark: if o.done { Mark::Done } else if Some(o) == now { Mark::Now } else { Mark::Later } })
        // a phone has room for the one to do now
        .filter(|l: &Objective| !g.touch || l.mark == Mark::Now)
        .collect();
    let first_time = !g.sim.state().tutorial.done;
    Some(Objectives {
        round: list.sprint.map_or(list.round.into(), |s| format!("{}, sprint {} of {}: {}", list.round, s.number, s.of, s.def.name)),
        done: list.done(),
        total: list.all.len(),
        lines,
        how: now.map(|o| o.how.clone()).unwrap_or_default(),
        progress: now.and_then(|o| progress(g, o)),
        keys: now.filter(|_| first_time).map(|o| keys_for(g, o.goal)).unwrap_or_default(),
        facts: vec![],
    })
}

fn progress(g: &Game, o: &ObjectiveView) -> Option<(String, f32)> {
    if let Some((there, all)) = o.count {
        return Some((format!("{there} / {all}"), there as f32 / all as f32));
    }
    let (cash, price) = (g.sim.state().company.cash, o.price?);
    Some((format!("{} / {}", money(cash.min(price)), money(price)), if price > 0.0 { (cash / price).min(1.0) as f32 } else { 1.0 }))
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
        ObjectiveGoal::Own { .. } | ObjectiveGoal::Train { .. } | ObjectiveGoal::Pitch => vec![hint(g, Bind::Research, "Research")],
        ObjectiveGoal::Stand { building, .. } | ObjectiveGoal::StandIn { building, .. } | ObjectiveGoal::Run { building, .. } => vec![take(building.into())],
        ObjectiveGoal::Hire { building, .. } if !has(g, building) => vec![take(building.into())],
        ObjectiveGoal::Hire { .. } => vec![hint(g, Bind::Open, "Open its panel")],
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
    let rest = name.chars().nth(1).is_some_and(char::is_uppercase);
    let name = if rest { name.to_string() } else { name[..1].to_lowercase() + &name[1..] };
    let vowel = name.to_lowercase().starts_with(['a', 'e', 'i', 'o']);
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
    chapter(g).or_else(|| link_in_hand(g)).or(said).or_else(|| g.guide.lesson.clone()).or_else(|| g.guide.hint.clone())
}

/// Tips that are put away for now, not for good.
const SAID: &str = "said";
const STUCK: &str = "stuck";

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

/// What is new and not yet explained: an area, a product, or what a model does that nobody asked for.
fn lesson(g: &mut Game) -> Option<Note> {
    if shop::here(g).is_some() {
        // the campus can wait outside
        return shop::lesson(g);
    }
    unvisited(g).map(area_lesson).or_else(|| product_lesson(g)).or_else(|| quirk_lesson(g))
}

/// Something waits in the Clients window.
fn client_news(g: &mut Game) -> Option<Note> {
    if !g.sim.state().tutorial.done || shop::here(g).is_some() {
        return None;
    }
    let told = g.sim.state().tutorial.tips_seen.clone();
    let mut note = crate::clients::news(g, |tip| told.iter().any(|t| t == tip))?;
    if !g.touch {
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

/// Mark every area, product and quirk as explained: for games that start with all of them.
pub fn explain_all(st: &mut GameState) {
    let areas = AREAS.iter().map(way_key);
    let products = PRODUCTS.iter().map(|p| format!("product:{}", p.kind.key()));
    let quirks = MODELS.iter().filter_map(|m| m.quirk()).map(|q| format!("quirk:{q:?}"));
    let all: Vec<String> = areas.chain(products).chain(quirks).collect();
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
    if !g.sim.state().campaign {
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

/// A model's quirk. Those of the models up to the IPO are for the player to find out, so they are explained once
/// they have done harm; later models come with theirs on the label.
fn quirk_lesson(g: &Game) -> Option<Note> {
    let st = g.sim.state();
    let bitten = |by: &str| st.tutorial.narrated.iter().any(|n| n == by);
    MODELS.iter().filter(|m| st.model_unlocked(m.id)).find_map(|m| {
        let quirk = m.quirk()?;
        let tip = format!("quirk:{quirk:?}");
        if seen(st, &tip) {
            return None;
        }
        let (name, text) = match quirk {
            Quirk::HacksTheTests if bitten("fake-green") => (
                "Hacks the tests",
                "Some of its broken blocks pass review: fake-green blocks. A reviewer on the same model misses them. One on an older model doesn't, and neither does a senior. An eval bench, from Series B on, finds every one.".to_string(),
            ),
            Quirk::Verbose if bitten("verbose") => (
                "Verbose",
                "It writes docs with every code block, and they block machines that don't take them. Put a smart splitter after the coder and lead the docs to an alignment office, which makes data out of them again.".to_string(),
            ),
            Quirk::HacksTheTests | Quirk::Verbose => return None,
            Quirk::Lazy | Quirk::Cautious | Quirk::OverEngineer => {
                let k = known_quirk(m.id)?;
                let place = if quirk == Quirk::Cautious { "between the data mine and the coders" } else { "right after the coders" };
                (k.name, format!("It {}. Put {} {place} and set it to {}: it makes up for that.", k.what, a(building(k.counter).name), k.recipe))
            }
        };
        Some(Note { title: format!("Model {} is different: {name}", m.id), icon: Some(Icon::Sign(Sign::Model)), text, tip, ..Note::default() })
    })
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
/// stopped. Not one that an objective is about to deal with.
fn stalled(g: &mut Game) -> Option<Note> {
    let ahead: Vec<MachineType> = g.guide.list.iter().flat_map(|l| &l.all).filter(|o| !o.done).filter_map(|o| about(o.goal)).collect();
    let idle = g.guide.idle >= IDLE_SECONDS;
    let st = g.sim.state();
    let candidates = st.entities.values().filter_map(|e| e.as_machine()).filter(|m| !ahead.contains(&m.ty));
    let (_, _, id) = candidates
        .filter_map(|m| {
            let reason = m.stall?;
            let down = matches!(reason, StallReason::Jammed | StallReason::NoPower | StallReason::NoCompute);
            let ticks = m.stall_ticks.unwrap_or(0);
            // a full belt is a source's normal life
            let normal = building(m.ty).input.is_none() && reason == StallReason::Blocked;
            let due = ticks as f64 >= DOWN_SECONDS * autonation_sim::config::TICKS_PER_SECOND as f64;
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
    let advice = tip.split_once(". ").filter(|(what, _)| status.message.starts_with(what)).map_or(tip, |(_, rest)| rest);
    let text = format!("The {}{place}: {} {advice}", lower(name), status.message);
    Some(Note { title: title.into(), icon: Some(Icon::Type(ty.into())), text, tip: reason.key().into(), ..Note::default() })
}

/// The same objective for minutes, with the cash for it: how it is done, step by step.
fn stuck(g: &Game) -> Option<Note> {
    if g.guide.waited < STUCK_SECONDS || g.guide.helped || g.panel.is_some() {
        return None;
    }
    let o = g.guide.list.as_ref()?.current()?;
    let st = g.sim.state();
    if o.price.is_some_and(|p| st.company.cash < p) {
        return None;
    }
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
        ObjectiveGoal::Feed { item, to } => {
            let from = source_of(g, item).map(|(m, port)| format!("{port} of {}", the(building(m).name)))?;
            format!("Take a belt in hand. Click {from}, then an input port of {}. The belt finds its way round what stands between.", the(building(to).name))
        }
        ObjectiveGoal::Power { building } | ObjectiveGoal::PowerFor { building, .. } => wire("power", "a generator", building),
        ObjectiveGoal::Compute { building } => wire("compute", "a server", building),
        ObjectiveGoal::Train { .. } | ObjectiveGoal::Make { .. } | ObjectiveGoal::Score { .. } | ObjectiveGoal::Sprint | ObjectiveGoal::Ship => return None,
    };
    Some(Note { title: format!("How to: {}", o.text), text, keys: keys_for(g, o.goal), tip: STUCK.into(), ..Note::default() })
}

/// A building of ours that an item comes out of, and by which port.
fn source_of(g: &Game, item: ItemKind) -> Option<(MachineType, &'static str)> {
    g.sim.state().entities.values().filter_map(|e| e.as_machine()).map(|m| (m.ty, work(m))).find_map(|(ty, b)| {
        if item == ItemKind::Bug && b.ports.iter().any(|p| p.kind == PortKind::Bug) {
            return Some((ty, "the bug port"));
        }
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
    let card = pick(g).map(|n| n.tip).filter(|t| t != SAID);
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
    let done = |l: &Option<ObjectivesView>| l.as_ref().map(|l| (l.round, l.done()));
    if let (Some((round, before)), Some((now_in, now))) = (done(&g.guide.list), done(&list))
        && round == now_in
        && now > before
    {
        g.sound.play(Cue::StepDone, None);
    }
    let current = list.as_ref().and_then(ObjectivesView::current).map(|o| o.goal);
    if current != g.guide.current {
        (g.guide.current, g.guide.waited, g.guide.helped) = (current, 0.0, false);
    }
    g.guide.list = list;
    g.guide.lesson = lesson(g);
    // what is broken comes before an invitation
    g.guide.hint = stalled(g).or_else(|| stuck(g)).or_else(|| shop::asking(g)).or_else(|| client_news(g));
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
        STUCK => g.guide.helped = true,
        _ => g.queue(ActionKind::DismissTip { tip }),
    }
}
