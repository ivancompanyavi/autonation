//! Where a cell of the map is in the world. The sim keeps every storey of the campus on one map, the upper
//! one `LEVEL_ROWS` rows further down; here it stands on top of the ground floor. The back rooms of the shops
//! that hire the company are on that map too, in cells of a metre: `BACK_ROOMS` says where they really are.

use autonation_sim::config::{AreaDef, JOBS, LEVEL_ROWS};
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

/// Where the cells of a shop's back room are in the world. They are smaller there: the machines fit on a desk.
struct BackRoom {
    /// its shop, in `JOBS`
    job: usize,
    /// the north-west corner of its first cell
    north_west: Vec2,
    cell: f32,
}

const BACK_ROOMS: [BackRoom; JOBS.len()] = [BackRoom { job: 0, north_west: Vec2::new(-50.0, 106.6), cell: 1.0 }];

impl BackRoom {
    fn area(&self) -> &'static AreaDef {
        &JOBS[self.job].room
    }

    /// The one a cell of the map is in.
    fn of(x: i32, y: i32) -> Option<&'static BackRoom> {
        BACK_ROOMS.iter().find(|r| r.area().contains(x, y))
    }
}

/// Metres across a cell: the campus's are `CELL`, a back room's are smaller.
pub fn cell_size(x: i32, y: i32) -> f32 {
    BackRoom::of(x, y).map_or(CELL, |r| r.cell)
}

/// How much smaller than on the campus belts, lines and what they carry are on a cell.
pub fn scale_at(x: i32, y: i32) -> f32 {
    cell_size(x, y) / CELL
}

/// The north-west corner of a cell, on its floor.
pub fn corner(x: i32, y: i32) -> Vec3 {
    if let Some(r) = BackRoom::of(x, y) {
        let a = r.area();
        let at = r.north_west + Vec2::new((x - a.x) as f32, (y - a.row()) as f32) * r.cell;
        return Vec3::new(at.x, floor_of(a.level), at.y);
    }
    let level = y.div_euclid(LEVEL_ROWS).max(0);
    Vec3::new(x as f32 * CELL, floor_of(level), (y - level * LEVEL_ROWS) as f32 * CELL)
}

/// The cell at a point of a storey, if the map reaches there. (Its column may still be off the map.)
pub fn cell_on(level: i32, p: Vec2) -> Option<(i32, i32)> {
    for r in &BACK_ROOMS {
        let a = r.area();
        let c = ((p - r.north_west) / r.cell).floor();
        let cell = (a.x + c.x as i32, a.row() + c.y as i32);
        if a.level == level && a.contains(cell.0, cell.1) {
            return Some(cell);
        }
    }
    let row = (p.y / CELL).floor() as i32;
    let cell = ((p.x / CELL).floor() as i32, row + level * LEVEL_ROWS);
    // the cells of a back room are not where the campus would have them
    ((0..LEVEL_ROWS).contains(&row) && BackRoom::of(cell.0, cell.1).is_none()).then_some(cell)
}

/// The cell under a point in the world.
pub fn cell_at(p: Vec3) -> Option<(i32, i32)> {
    cell_on(level_at(p.y), Vec2::new(p.x, p.z))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cell_is_found_where_it_is() {
        let rooms = JOBS.iter().map(|j| &j.room).chain(autonation_sim::config::AREAS);
        for a in rooms {
            for (x, y) in (a.row()..a.row() + a.height).flat_map(|y| (a.x..a.x + a.width).map(move |x| (x, y))) {
                let half = cell_size(x, y) / 2.0;
                let middle = corner(x, y) + Vec3::new(half, 0.0, half);
                assert_eq!(cell_at(middle), Some((x, y)), "{} at {middle}", a.id);
                assert_eq!(cell_at(corner(x, y) + Vec3::new(0.01, 0.0, 0.01)), Some((x, y)), "{}", a.id);
            }
        }
    }

    #[test]
    fn a_back_room_has_its_own_measure_and_is_nowhere_else() {
        let a = &JOBS[0].room;
        let across = corner(a.x + a.width - 1, a.row()) - corner(a.x, a.row());
        assert_eq!(across, Vec3::X * (a.width - 1) as f32);
        assert_eq!((cell_size(a.x, a.row()), cell_size(0, 0)), (1.0, CELL));
        // the place the campus's own measure would give it is empty ground
        assert_eq!(cell_at(Vec3::new(a.x as f32 + 0.5, 0.0, a.row() as f32 + 0.5) * CELL), None);
    }
}
