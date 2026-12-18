//! Derived index from cells to entities. Rebuilt after every change, never saved.

use crate::config::{MAP_DEPTH, MAP_WIDTH, def};
use crate::types::{Dir, Entity, State};

#[derive(Default)]
pub struct Layout {
    cells: Vec<Option<usize>>,
}

pub fn in_bounds(x: i32, z: i32) -> bool {
    x >= 0 && z >= 0 && x < MAP_WIDTH && z < MAP_DEPTH
}

impl Layout {
    pub fn build(state: &State) -> Layout {
        let mut cells = vec![None; (MAP_WIDTH * MAP_DEPTH) as usize];
        for (i, e) in state.entities.iter().enumerate() {
            for (x, z) in footprint(e) {
                if in_bounds(x, z) {
                    cells[(z * MAP_WIDTH + x) as usize] = Some(i);
                }
            }
        }
        Layout { cells }
    }

    /// Index into `state.entities` of whatever covers this cell.
    pub fn at(&self, x: i32, z: i32) -> Option<usize> {
        if !in_bounds(x, z) {
            return None;
        }
        self.cells[(z * MAP_WIDTH + x) as usize]
    }
}

pub fn footprint(e: &Entity) -> impl Iterator<Item = (i32, i32)> {
    cells_of(e.x, e.z, def(e.kind).size)
}

pub fn cells_of(x: i32, z: i32, size: i32) -> impl Iterator<Item = (i32, i32)> {
    (0..size).flat_map(move |dz| (0..size).map(move |dx| (x + dx, z + dz)))
}

/// The cell just outside a footprint on one side; the port on that side.
pub fn side_cell(x: i32, z: i32, size: i32, side: Dir) -> (i32, i32) {
    match side {
        Dir::N => (x, z - 1),
        Dir::E => (x + size, z),
        Dir::S => (x + size - 1, z + size),
        Dir::W => (x - 1, z + size - 1),
    }
}
