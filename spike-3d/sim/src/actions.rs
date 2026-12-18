//! Player actions: the only way anything outside the sim changes the world.

use crate::config::def;
use crate::layout::{Layout, cells_of, in_bounds};
use crate::types::{Action, Dir, Entity, Kind, State};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceError {
    OutOfBounds,
    Occupied,
}

pub fn can_place(layout: &Layout, kind: Kind, x: i32, z: i32) -> Result<(), PlaceError> {
    for (cx, cz) in cells_of(x, z, def(kind).size) {
        if !in_bounds(cx, cz) {
            return Err(PlaceError::OutOfBounds);
        }
        if layout.at(cx, cz).is_some() {
            return Err(PlaceError::Occupied);
        }
    }
    Ok(())
}

/// Applies one action. Returns true when the world changed.
pub fn apply(state: &mut State, layout: &Layout, action: Action) -> bool {
    match action {
        Action::Place { kind, x, z, dir } => {
            if can_place(layout, kind, x, z).is_err() {
                return false;
            }
            let id = state.next_id;
            state.next_id += 1;
            state.entities.push(new_entity(id, kind, x, z, dir));
            true
        }
        Action::Remove { x, z } => match layout.at(x, z) {
            Some(i) => {
                state.entities.remove(i);
                true
            }
            None => false,
        },
        Action::Rotate { x, z } => match layout.at(x, z) {
            Some(i) => {
                let e = &mut state.entities[i];
                e.dir = e.dir.cw();
                true
            }
            None => false,
        },
    }
}

pub fn new_entity(id: u32, kind: Kind, x: i32, z: i32, dir: Dir) -> Entity {
    Entity {
        id,
        kind,
        x,
        z,
        dir,
        input: Vec::new(),
        output: None,
        progress: 0,
        working: false,
    }
}
