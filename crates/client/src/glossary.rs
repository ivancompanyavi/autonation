//! The Glossary: everything the player has unlocked, what each thing is for, where it is made and who needs it. Names
//! of things lead to their own page. What is not open yet is only counted. What is unlocked, and who makes what, is the sim's business
//! (`autonation_sim::glossary`).

use autonation_sim::EntityType;
use autonation_sim::config::Thing;
use autonation_sim::entities::{entity_name, words_inside};
use autonation_sim::goals::{goal_view, made};
use autonation_sim::glossary::{ThingView, UseView, glossary, thing_words};
use autonation_sim::inspect::{IoLine, IoWhat, js_num, rate, recipes_of_type, unlock_hint};

use crate::build_menu::{Category, describe, menu_order, more_later, terms};
use crate::game::{Command, Game};
use crate::gear;
use crate::hud::{Button, MAKES, TAKES, Weight, row};
use crate::icons::{Icon, Sign};
use crate::shop;

pub const TITLE: &str = "Glossary";

/// What a page is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    Thing(Thing),
    Type(EntityType),
}

/// A name in the list or on a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub icon: Option<Icon>,
    pub name: String,
    pub note: String,
    /// the recipe a building has to be set to
    pub badge: String,
    /// the page it leads to, if it has one
    pub to: Option<Subject>,
    /// the page being read
    pub chosen: bool,
}

impl Entry {
    fn new(icon: Option<Icon>, name: impl Into<String>, to: Option<Subject>) -> Entry {
        Entry { icon, name: name.into(), note: String::new(), badge: String::new(), to, chosen: false }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub title: String,
    pub entries: Vec<Entry>,
}

/// One page: what it is, then who makes and needs it, or what it makes and needs itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub icon: Icon,
    pub title: String,
    pub text: String,
    /// (what, how much)
    pub facts: Vec<(String, String)>,
    pub groups: Vec<Group>,
    /// a building can be picked up from here
    pub build: Option<Button>,
    /// its recipe can be kept on screen
    pub pin: Option<Button>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Glossary {
    pub list: Vec<Group>,
    pub page: Page,
}

/// The page to open on: what is in hand or aimed at, if anything is.
pub(crate) fn at_hand(g: &Game) -> Option<Subject> {
    let aimed = || g.target.entity.and_then(|id| g.sim.entity(id)).map(|e| e.ty());
    g.hand.or_else(aimed).map(Subject::Type)
}

fn icon(t: Thing) -> Icon {
    match t {
        Thing::Item(k) => Icon::Item(k),
        Thing::Power => Icon::Sign(Sign::Power),
        Thing::Compute => Icon::Sign(Sign::Compute),
        Thing::Points => Icon::Item(autonation_sim::ItemKind::ReviewedPaper),
    }
}

/// The name inside a sentence.
fn inside(t: &Thing) -> String {
    match t {
        Thing::Item(k) => words_inside(*k),
        t => thing_words(*t).to_lowercase(),
    }
}

fn much(t: Thing, n: f64) -> String {
    match t {
        Thing::Power => format!("{} MW", rate(n)),
        Thing::Compute => format!("{} tok/s", rate(n)),
        _ => format!("{}/min", rate(n)),
    }
}

/// "AI features and integrations", "data, designed stories or planned stories".
fn listed(others: &[Vec<Thing>]) -> String {
    let either = |same: &Vec<Thing>| match same.as_slice() {
        [rest @ .., last] if !rest.is_empty() => format!("{} or {}", rest.iter().map(inside).collect::<Vec<_>>().join(", "), inside(last)),
        same => same.iter().map(inside).collect(),
    };
    others.iter().map(either).collect::<Vec<_>>().join(" and ")
}

/// A building that makes a thing, or needs it.
fn user(t: Thing, u: &UseView, made: bool) -> Entry {
    let ty = EntityType::from(u.building);
    let others = listed(&u.others);
    let flows = matches!(t, Thing::Power | Thing::Compute);
    let does = match (made, u.others.is_empty()) {
        (true, true) => String::new(),
        (true, false) => format!("out of {others}"),
        _ if u.checks => "checks them and hands them on".into(),
        (false, true) if u.sells => "sells them for cash".into(),
        (false, true) => String::new(),
        // what runs on power is too much of everything to list
        (false, false) if flows => String::new(),
        (false, false) => format!("makes {others}"),
    };
    let amount = u.amount.map(|n| if flows { much(t, n) } else { format!("Up to {}", much(t, n)) });
    let note = match amount {
        Some(n) if does.is_empty() => n,
        Some(n) => format!("{n}, {does}"),
        None => does[..1.min(does.len())].to_uppercase() + does.get(1..).unwrap_or(""),
    };
    let badge = u.recipe.unwrap_or_default().to_string();
    Entry { note, badge, ..Entry::new(Some(Icon::Type(ty)), entity_name(ty), Some(Subject::Type(ty))) }
}

/// The buildings that make a thing, or need it: those the player can have, and how many more there will be.
fn users(title: &str, t: Thing, all: &[UseView], made: bool) -> Group {
    let open: Vec<_> = all.iter().filter(|u| u.locked.is_none()).collect();
    let shut = all.len() - open.len();
    let later = if open.is_empty() { Some(format!("{shut} later")) } else { more_later(shut) };
    Group { title: title.into(), entries: open.into_iter().map(|u| user(t, u, made)).chain(later.map(to_come)).collect() }
}

/// The line that counts what is not open yet. It leads nowhere.
fn to_come(count: String) -> Entry {
    Entry::new(None, count, None)
}

fn thing_page(v: &ThingView) -> Page {
    let mut groups = vec![users("Made in", v.thing, &v.made_in, true)];
    if !v.needed_by.is_empty() {
        groups.push(users("Needed by", v.thing, &v.needed_by, false));
    }
    let worth = v.worth.filter(|n| *n > 1.0).map(|n| ("Worth".into(), format!("{} features", js_num(n))));
    Page { icon: icon(v.thing), title: v.name.into(), text: v.text.into(), facts: worth.into_iter().collect(), groups, build: None, pin: None }
}

/// A line of what a building takes or makes, which leads to the thing if it is in the glossary.
fn line(l: &IoLine, known: &[ThingView]) -> Entry {
    let thing = match l.what {
        IoWhat::Item | IoWhat::Ship => l.kind.map(Thing::Item),
        IoWhat::Power => Some(Thing::Power),
        IoWhat::Compute => Some(Thing::Compute),
        IoWhat::Research => Some(Thing::Points),
        IoWhat::Crew | IoWhat::Training | IoWhat::Nothing => None,
    };
    let r = row(l);
    let to = thing.filter(|t| known.iter().any(|v| v.thing == *t)).map(Subject::Thing);
    Entry { note: r.detail, ..Entry::new(r.icon, r.name, to) }
}

fn type_page(g: &mut Game, ty: EntityType, known: &[ThingView]) -> Page {
    let v = describe(g, ty);
    let mut facts = terms(g, ty, &v);
    facts.retain(|(what, _)| what != "Recipes");
    facts.push(("Size".into(), format!("{0} x {0}", v.size)));
    let recipes = ty.machine().map(|m| recipes_of_type(g.sim.world(), m)).unwrap_or_default();
    let set_to = recipes.first().map_or(String::new(), |r| format!(", set to {}", r.name.to_lowercase()));
    let mut groups = Vec::new();
    if let Some(io) = &v.io {
        for (title, lines) in [(TAKES, &io.needs), (MAKES, &io.makes)] {
            groups.push(Group { title: format!("{title}{set_to}"), entries: lines.iter().map(|l| line(l, known)).collect() });
        }
    }
    if !recipes.is_empty() {
        let recipe = |r: &autonation_sim::inspect::RecipeView| {
            let thing = r.makes.map_or(Thing::Points, Thing::Item);
            let to = known.iter().any(|v| v.thing == thing).then_some(Subject::Thing(thing));
            Entry { note: r.summary.into(), ..Entry::new(Some(icon(thing)), r.name, to) }
        };
        let open: Vec<_> = recipes.iter().filter(|r| r.locked.is_none()).collect();
        let later = more_later(recipes.len() - open.len());
        groups.push(Group { title: "Its recipes: choose one in its panel".into(), entries: open.into_iter().map(recipe).chain(later.map(to_come)).collect() });
    }
    let belongs = ty.machine().is_some_and(|m| autonation_sim::config::building(m).small) == shop::here(g).is_some();
    let open = belongs && gear::at_work(g) && unlock_hint(g.sim.world(), ty).is_none();
    let build = open.then(|| Button { weight: Weight::Primary, ..Button::new("Build it", Command::Hold(ty)) });
    Page { icon: Icon::Type(ty), title: v.name.into(), text: v.summary.into(), facts, groups, build, pin: None }
}

/// Keep the recipe under the goal, or take it off.
fn pin(g: &mut Game, t: Thing) -> Option<Button> {
    let Thing::Item(item) = t else { return None };
    goal_view(g.sim.world())?;
    let pinned = g.sim.state().tutorial.pins.contains(&item);
    (pinned || made(g.sim.world(), item).is_some()).then(|| Button::new(if pinned { "Unpin the recipe" } else { "Pin the recipe" }, Command::Pin(item)))
}

pub(crate) fn window(g: &mut Game) -> Option<Glossary> {
    let known = glossary(g.sim.world());
    let now = match g.reading {
        Some(Subject::Thing(t)) if !known.iter().any(|v| v.thing == t) => None,
        other => other,
    }
    .or_else(|| known.first().map(|v| Subject::Thing(v.thing)))?;
    let page = match now {
        Subject::Thing(t) => Page { pin: pin(g, t), ..thing_page(known.iter().find(|v| v.thing == t)?) },
        Subject::Type(ty) => type_page(g, ty, &known),
    };
    let entry = |icon: Icon, name: &str, to: Subject| Entry { chosen: to == now, ..Entry::new(Some(icon), name, Some(to)) };
    let things = |title: &str, on_belts: bool| Group {
        title: title.into(),
        entries: known.iter().filter(|v| matches!(v.thing, Thing::Item(_)) == on_belts).map(|v| entry(icon(v.thing), v.name, Subject::Thing(v.thing))).collect(),
    };
    let mut list = vec![things("On the belts", true), things("Without a belt", false)];
    let open = autonation_sim::tutorial::unlocked_types(g.sim.state());
    let small: Vec<EntityType> = open.iter().copied().filter(|t| t.machine().is_some_and(|m| autonation_sim::config::building(m).small)).collect();
    let types: Vec<EntityType> = menu_order().into_iter().filter(|t| open.contains(t)).chain(small).collect();
    for c in Category::ALL {
        let entries = types.iter().filter(|t| Category::of(**t) == c).map(|&t| entry(Icon::Type(t), entity_name(t), Subject::Type(t))).collect();
        list.push(Group { title: c.title().into(), entries });
    }
    list.retain(|s| !s.entries.is_empty());
    Some(Glossary { list, page })
}
