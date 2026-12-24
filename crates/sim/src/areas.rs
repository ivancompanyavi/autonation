//! The campus: which part of the map is whose, and where things may stand on it. The areas and the
//! gates between them are data (AREAS, GATES in config); each area after the Garage is an upgrade
//! in the Research shop. The upper floors lie below the ground floor on the map, `LEVEL_ROWS` rows
//! further down each, so one grid holds the whole campus and two floors never touch on it.
//!
//! A game without a campus (`GameState::campus` is false) is played on one open map: that is for
//! tests.

use crate::config::{AREAS, AreaDef, GATES, LEVEL_ROWS, UPGRADES, building, job};
use crate::types::{EntityType, GameState};
use crate::upgrades::{upgrade_available, upgrade_unlocked};

/// What a cell of the map is good for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ground {
    /// anything can stand here
    Floor,
    /// a gate between two areas: belts and lines only
    Gate,
    /// the back room of a shop that hired us: desk-sized machines, belts and lines
    Shop,
    /// walls, the outdoors, and areas that are not bought yet
    Closed,
}

pub fn area(id: &str) -> Option<&'static AreaDef> {
    AREAS.iter().find(|a| a.id == id)
}

impl AreaDef {
    /// The area's first row on the map.
    pub fn row(&self) -> i32 {
        self.y + self.level * LEVEL_ROWS
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.row() && y < self.row() + self.height
    }
}

/// The area a cell belongs to. Gates and walls belong to none.
pub fn area_at(x: i32, y: i32) -> Option<&'static AreaDef> {
    AREAS.iter().find(|a| a.contains(x, y))
}

/// Whether the player may build in `a`: the Garage always, the others once bought. A sandbox owns
/// them all, like every other unlock.
pub fn owns_area(state: &GameState, a: &AreaDef) -> bool {
    !a.for_sale || upgrade_unlocked(state, a.id)
}

/// How much more compute a server at (x, y) supplies for being where it is.
pub fn compute_factor(state: &GameState, x: i32, y: i32) -> f64 {
    if state.campus { area_at(x, y).map_or(1.0, |a| a.compute_factor) } else { 1.0 }
}

/// What each cell of the map is good for right now.
pub fn ground(state: &GameState) -> Vec<Ground> {
    let n = (state.width * state.height).max(0) as usize;
    if !state.campus {
        return vec![Ground::Floor; n];
    }
    let mut cells = vec![Ground::Closed; n];
    let mut fill = |x: i32, y: i32, w: i32, h: i32, what: Ground| {
        for cy in y.max(0)..(y + h).min(state.height) {
            for cx in x.max(0)..(x + w).min(state.width) {
                cells[(cy * state.width + cx) as usize] = what;
            }
        }
    };
    let owned = |id: &str| area(id).is_some_and(|a| owns_area(state, a));
    for a in AREAS.iter().filter(|a| owned(a.id)) {
        fill(a.x, a.row(), a.width, a.height, Ground::Floor);
    }
    for g in GATES.iter().filter(|g| g.between.iter().all(|id| owned(id))) {
        fill(g.x, g.y, g.width, g.height, Ground::Gate);
    }
    for r in state.jobs.iter().filter_map(|j| job(&j.id)).map(|j| &j.room) {
        fill(r.x, r.row(), r.width, r.height, Ground::Shop);
    }
    cells
}

/// Why `ty` can't have a cell on this ground, if it can't.
pub fn refusal(ground: Ground, ty: EntityType, x: i32, y: i32) -> Option<&'static str> {
    let small = ty.machine().is_some_and(|m| building(m).small);
    match ground {
        Ground::Floor | Ground::Gate if small => Some("That belongs in the back room of a shop"),
        Ground::Shop if ty.machine().is_some() && !small => Some("That is far too big for a back room"),
        Ground::Floor | Ground::Shop => None,
        Ground::Gate if ty.machine().is_none() => None,
        Ground::Gate => Some("That would block the gate"),
        // in an area, so closed because nobody bought it
        Ground::Closed if area_at(x, y).is_some() => Some("That area is not yours yet: buy it in Research"),
        Ground::Closed => Some("The wall is in the way"),
    }
}

/// The areas offered now that nobody bought yet.
pub fn areas_for_sale(state: &GameState) -> Vec<&'static AreaDef> {
    if !state.campus || !state.campaign {
        return vec![];
    }
    let open = |id: &str| UPGRADES.iter().any(|u| u.id == id && upgrade_available(state, u));
    AREAS.iter().filter(|a| a.for_sale && open(a.id)).collect()
}

