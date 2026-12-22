//! Where a cell of the map is in the world. The sim keeps every storey of the campus on one map, the upper
//! one `LEVEL_ROWS` rows further down; here it stands on top of the ground floor.

use autonation_sim::config::LEVEL_ROWS;
use glam::{Vec2, Vec3};

use crate::models::CELL;

/// Metres from one floor to the next.
pub const LEVEL_HEIGHT: f32 = 16.0;
/// Someone this close under a floor counts as standing on it.
const NEARLY: f32 = 0.6;

/// The storey of a point: 0 is the ground floor.
pub fn level_at(y: f32) -> i32 {
    if y >= LEVEL_HEIGHT - NEARLY { 1 } else { 0 }
}

/// Height of a storey's floor.
pub fn floor_of(level: i32) -> f32 {
    level as f32 * LEVEL_HEIGHT
}

/// The north-west corner of a cell, on its floor.
pub fn corner(x: i32, y: i32) -> Vec3 {
    let level = y.div_euclid(LEVEL_ROWS).max(0);
    Vec3::new(x as f32 * CELL, floor_of(level), (y - level * LEVEL_ROWS) as f32 * CELL)
}

/// The cell at a point of a storey, if the map reaches there. (Its column may still be off the map.)
pub fn cell_on(level: i32, p: Vec2) -> Option<(i32, i32)> {
    let row = (p.y / CELL).floor() as i32;
    (0..LEVEL_ROWS).contains(&row).then(|| ((p.x / CELL).floor() as i32, row + level * LEVEL_ROWS))
}

/// The cell under a point in the world.
pub fn cell_at(p: Vec3) -> Option<(i32, i32)> {
    cell_on(level_at(p.y), Vec2::new(p.x, p.z))
}
