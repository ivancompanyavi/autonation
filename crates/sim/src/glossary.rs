//! The glossary: every thing the player can make so far, what it is, where it is made and who needs it. All of it is
//! read off the BUILDINGS table, so a new building or recipe is in it by itself; only the descriptions are written
//! (`THINGS` in `config/glossary.rs`).

use crate::config::{BuildingDef, RecipeDef, Sink, THINGS, Thing, ThingDef, Unit, building, product};
use crate::entities::{compute_demand, item_words, needs_compute, needs_power, power_demand, slot_for, slots_of, story_parts};
use crate::inspect::{known_recipes, unlock_hint};
use crate::rates::machine_max_rates;
use crate::recipes::recipe_hint;
use crate::tutorial::unlocked_types;
use crate::types::{EntityType, MachineEntity, MachineType, src};
use crate::world::World;

/// What the player calls a thing.
pub fn thing_words(t: Thing) -> &'static str {
    match t {
        Thing::Item(k) => item_words(k),
        Thing::Power => "Power",
        Thing::Compute => "Compute",
        Thing::Points => "Research points",
    }
}

/// A building that makes or needs a thing, doing one of its jobs.
#[derive(Clone, Debug, PartialEq)]
pub struct UseView {
    pub building: MachineType,
    /// the recipe it has to be set to, if it has several to choose from
    pub recipe: Option<&'static str>,
    /// how much of the thing it makes or takes at full speed: items or points a minute, MW, tok/s. None where that
    /// depends on what arrives
    pub amount: Option<f64>,
    /// what else is in it: what it is made out of (each with what does as well), or what it is made into
    pub others: Vec<Vec<Thing>>,
    /// it hands the same thing on, once it has been looked at
    pub checks: bool,
    /// it is sold here
    pub sells: bool,
    /// how it opens, while the player can't have it
    pub locked: Option<String>,
}

/// An entry of the glossary.
#[derive(Clone, Debug, PartialEq)]
pub struct ThingView {
    pub thing: Thing,
    pub name: &'static str,
    pub text: &'static str,
    /// what one sells for, counted in features
    pub worth: Option<f64>,
    pub made_in: Vec<UseView>,
    pub needed_by: Vec<UseView>,
}

/// One job of one building.
struct Job {
    ty: MachineType,
    recipe: Option<&'static RecipeDef>,
    named: bool,
    locked: Option<String>,
    /// one of these, with the newest model in it where agents work
    m: MachineEntity,
}

impl Job {
    fn work(&self) -> &'static BuildingDef {
        self.recipe.map_or_else(|| building(self.ty), |r| &r.work)
    }
}

/// Every job of every building the player has, or will have. The machines of shops only count once they are hired there,
/// and a recipe that a client could teach only once it is learned.
fn jobs(w: &World) -> Vec<Job> {
    let open = unlocked_types(&w.state);
    let model = w.newest_model();
    let mut out = vec![];
    for ty in MachineType::ALL {
        let def = building(ty);
        let has = open.contains(&EntityType::Machine(ty));
        if def.link.is_some() || def.routes || def.sink == Some(Sink::Destroy) || def.small && !has {
            continue;
        }
        let shut = if has { None } else { unlock_hint(w, ty.into()) };
        let mut add = |recipe: Option<&'static RecipeDef>, named| {
            let mut m = MachineEntity::stand_in(ty, def.agent.is_some().then(|| model.clone()));
            m.recipe = recipe.map(|r| r.id.into());
            // a recipe can open long after its building
            let locked = recipe.and_then(|r| recipe_hint(&w.state, ty, r)).or_else(|| shut.clone());
            out.push(Job { ty, recipe, named, locked, m });
        };
        if def.recipes.is_empty() {
            add(None, false);
            continue;
        }
        let known: Vec<_> = known_recipes(w, ty).collect();
        known.iter().for_each(|r| add(Some(r), known.len() > 1));
    }
    out
}

fn makes(def: &BuildingDef) -> Vec<Thing> {
    let supplied = def.supplies.map(|s| if s.unit == Unit::MW { Thing::Power } else { Thing::Compute });
    let items = def.output.or(def.sells).map(Thing::Item);
    items.into_iter().chain(supplied).chain(def.points.map(|_| Thing::Points)).collect()
}

fn takes(def: &'static BuildingDef, t: Thing) -> bool {
    match t {
        Thing::Item(k) => slot_for(def, k).is_some(),
        Thing::Power => needs_power(def),
        Thing::Compute => needs_compute(def),
        Thing::Points => false,
    }
}

/// How much of a thing a job takes (or makes) at full speed.
fn amount(w: &World, j: &Job, t: Thing, made: bool) -> Option<f64> {
    let (def, src) = (j.work(), src(&w.state));
    let rates = || machine_max_rates(&j.m, src);
    let some = match t {
        Thing::Power | Thing::Compute if made => def.supplies.map(|s| s.amount),
        Thing::Power => Some(power_demand(&j.m, src)),
        Thing::Compute => Some(compute_demand(&j.m, src)),
        Thing::Points => rates()?.out.get("points").copied(),
        Thing::Item(k) if made => rates()?.out.get(k.key()).copied(),
        // what does as well as the usual kind can count for more than one of it
        Thing::Item(k) => rates()?.inp.get(slot_for(def, k)?.kind.key()).map(|n| n / story_parts(&j.m, k)),
    };
    some.filter(|n| *n > 0.0)
}

fn view(w: &World, j: &Job, t: Thing, made: bool) -> UseView {
    let def = j.work();
    let others = if made {
        let items = slots_of(def).into_iter().map(|s| std::iter::once(s.kind).chain(s.also_accepts.iter().copied()).map(Thing::Item).collect());
        // what supplies compute lives on power and nothing else
        let power = (t == Thing::Compute).then(|| vec![Thing::Power]);
        items.chain(power).collect()
    } else {
        makes(def).into_iter().map(|m| vec![m]).collect()
    };
    UseView {
        building: j.ty,
        recipe: j.recipe.filter(|_| j.named).map(|r| r.name),
        amount: amount(w, j, t, made),
        others,
        checks: !made && makes(def).contains(&t),
        sells: def.sink == Some(Sink::Ship) || def.sells.is_some(),
        locked: j.locked.clone(),
    }
}

/// Those the player can have come first.
fn sorted(mut all: Vec<UseView>) -> Vec<UseView> {
    all.sort_by_key(|u| u.locked.is_some());
    all
}

fn entry(w: &World, d: &ThingDef, jobs: &[Job]) -> Option<ThingView> {
    let t = d.thing;
    // whoever only looks at something doesn't make it
    let made_in = sorted(jobs.iter().filter(|j| makes(j.work()).contains(&t) && !takes(j.work(), t)).map(|j| view(w, j, t, true)).collect());
    if made_in.first().is_none_or(|u| u.locked.is_some()) {
        return None;
    }
    let needed_by = sorted(jobs.iter().filter(|j| takes(j.work(), t)).map(|j| view(w, j, t, false)).collect());
    let worth = if let Thing::Item(k) = t { product(k).map(|p| p.value) } else { None };
    Some(ThingView { thing: t, name: thing_words(t), text: d.text, worth, made_in, needed_by })
}

/// Everything there is a way to make now, in the order of THINGS.
pub fn glossary(w: &World) -> Vec<ThingView> {
    let jobs = jobs(w);
    THINGS.iter().filter_map(|d| entry(w, d, &jobs)).collect()
}
