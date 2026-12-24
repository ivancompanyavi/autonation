//! Buildings that can do several jobs (`recipes` in the BUILDINGS table): which one a machine is set to,
//! which ones are open, and choosing another. `entities::work` gives the numbers of the one chosen.

use crate::clients::has_learned;
use crate::config::{BuildingDef, Opens, RecipeDef, building, milestone, upgrade_def};
use crate::jobs::room_changed;
use crate::sprints::opens_when;
use crate::types::{GameState, Layer, MachineEntity, MachineType};
use crate::upgrades::upgrade_unlocked;
use crate::world::World;

/// The recipe a machine is set to (its building's first, until another is chosen), or None if it has none.
pub fn recipe_of(m: &MachineEntity) -> Option<&'static RecipeDef> {
    let all = building(m.ty).recipes;
    let chosen = m.recipe.as_deref().and_then(|id| all.iter().find(|r| r.id == id));
    chosen.or(all.first())
}

/// How a recipe the player can't choose yet opens, or None if it is open. A sandbox has them all.
pub fn recipe_hint(state: &GameState, ty: MachineType, r: &RecipeDef) -> Option<String> {
    if !state.campaign {
        return None;
    }
    if !has_learned(state, ty, r.id) {
        return Some("A client can teach it".into());
    }
    if let Some(round) = r.work.requires_milestone.filter(|&i| i > 0 && !state.milestone_reached(i)) {
        return Some(format!("Opens at {}", milestone(round).map_or("next", |m| m.round)));
    }
    if let Some(hint) = opens_when(state, Opens::Recipe(ty, r.id)) {
        return Some(hint);
    }
    let upgrade = r.work.requires_upgrade.filter(|u| !upgrade_unlocked(state, u))?;
    Some(format!("Buy {} in Research", upgrade_def(upgrade).map_or(upgrade, |u| u.name)))
}

/// Every recipe open right now, with the building that has it.
pub fn open_recipes(state: &GameState, ty: MachineType) -> impl Iterator<Item = &'static RecipeDef> + '_ {
    building(ty).recipes.iter().filter(move |r| recipe_hint(state, ty, r).is_none())
}

/// Set the building at (x, y) to another recipe. It starts empty: what it held belonged to the old one.
pub fn set_recipe(w: &mut World, x: i32, y: i32, id: &str) {
    let at = w.id_at(x, y, Layer::Building);
    let Some(m) = at.and_then(|id| w.state.machine(id)).filter(|m| !building(m.ty).recipes.is_empty()) else {
        return w.warn("That building does one thing only.");
    };
    let (mid, ty) = (m.id, m.ty);
    let Some(recipe) = building(ty).recipes.iter().find(|r| r.id == id) else {
        return w.warn(format!("A {} has no such recipe.", building(ty).name.to_lowercase()));
    };
    if recipe_of(m).is_some_and(|now| now.id == id) {
        return;
    }
    if let Some(hint) = recipe_hint(&w.state, ty, recipe) {
        return w.warn(format!("{} is not available yet. {hint}.", recipe.name));
    }
    let first = building(ty).recipes[0].id == id;
    let m = w.state.machine_mut(mid).unwrap();
    m.recipe = (!first).then(|| id.to_string());
    empty(m);
    w.invalidate();
    room_changed(w, x, y);
}

/// Throw out what a machine holds and stop what it was doing.
pub fn empty(m: &mut MachineEntity) {
    for items in [&mut m.input, &mut m.working, &mut m.output, &mut m.rejects] {
        items.clear();
    }
    m.running = false;
    m.progress = 0.0;
    m.bugs = None;
    m.jammed = false;
}

/// Whether a machine does the job of a recipe, by that recipe or by another that comes to the same: a crunch writes
/// code too.
pub fn does(m: &MachineEntity, recipe: &str) -> bool {
    let Some(asked) = building(m.ty).recipes.iter().find(|r| r.id == recipe).map(|r| &r.work) else { return false };
    let job = |d: &BuildingDef| (d.output, d.writes_code.is_some(), d.points.is_some(), d.treats.is_some());
    recipe_of(m).is_some_and(|r| job(&r.work) == job(asked))
}
