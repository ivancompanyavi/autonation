//! The campus: which part of the map is whose, and where things may stand on it. The areas and the
//! gates between them are data (AREAS, GATES in config); each area after the Garage is an upgrade
//! in the Research shop. The upper floors lie below the ground floor on the map, `LEVEL_ROWS` rows
//! further down each, so one grid holds the whole campus and two floors never touch on it.
//!
//! A game without a campus (`GameState::campus` is false) is played on one open map: the frozen 2D
//! game, which has no way to show or sell areas, and layouts for tests.

use crate::cash::refund;
use crate::config::{AREAS, AreaDef, CAMPUS_HEIGHT, CAMPUS_WIDTH, GATES, LEVEL_ROWS, UPGRADES, UpgradeEffect, building, job};
use crate::entities::size_of;
use crate::types::{Entity, EntityType, GameState};
use crate::upgrades::{owns_upgrade, upgrade_available, upgrade_unlocked};
use crate::world::World;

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

/// Bring a game from an open map (a save from before the campus) onto it. The company already
/// closed some rounds, so it gets the areas they offer. Its factory moves as it stands into the first
/// area it fits in, the Garage if it can; what fits nowhere is taken down for a full refund. Returns
/// how many things that was.
pub fn move_to_campus(w: &mut World) -> usize {
    if w.state.campus {
        return 0;
    }
    w.state.campus = true;
    (w.state.width, w.state.height) = (CAMPUS_WIDTH, CAMPUS_HEIGHT);
    for u in UPGRADES {
        let earned = matches!(u.effect, UpgradeEffect::Area { .. }) && w.state.campaign && w.state.milestone_reached(u.requires_milestone);
        if earned && !owns_upgrade(&w.state, u.id) {
            w.state.upgrades.push(u.id.to_string());
        }
    }
    w.invalidate();
    if let Some((dx, dy)) = shift_into_an_area(&w.state) {
        for e in w.state.entities.values_mut() {
            e.set_pos(e.x() + dx, e.y() + dy);
        }
        if let Some(t) = &mut w.state.training {
            (t.x, t.y) = (t.x + dx, t.y + dy);
        }
    }
    let ground = ground(&w.state);
    let stays = |e: &Entity| {
        let size = size_of(e.ty());
        (0..size * size).all(|i| {
            let (x, y) = (e.x() + i % size, e.y() + i / size);
            w.in_bounds(x, y) && refusal(ground[w.cell(x, y)], e.ty(), x, y).is_none()
        })
    };
    let homeless: Vec<u32> = w.state.entities.values().filter(|e| !stays(e)).map(Entity::id).collect();
    for id in &homeless {
        let paid = w.state.entities.remove(id).and_then(|e| e.paid()).unwrap_or(0.0);
        refund(w, paid);
    }
    w.invalidate();
    homeless.len()
}

/// How far everything built has to move to stand inside one owned area.
fn shift_into_an_area(state: &GameState) -> Option<(i32, i32)> {
    let all = || state.entities.values();
    let (x0, y0) = (all().map(Entity::x).min()?, all().map(Entity::y).min()?);
    let x1 = all().map(|e| e.x() + size_of(e.ty())).max()?;
    let y1 = all().map(|e| e.y() + size_of(e.ty())).max()?;
    let a = AREAS.iter().find(|a| owns_area(state, a) && x1 - x0 <= a.width && y1 - y0 <= a.height)?;
    // no further than it takes
    let shift = |lo: i32, hi: i32, from: i32, to: i32| if lo < from { from - lo } else { (to - hi).min(0) };
    Some((shift(x0, x1, a.x, a.x + a.width), shift(y0, y1, a.row(), a.row() + a.height)))
}
