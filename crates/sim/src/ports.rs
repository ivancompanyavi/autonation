//! Where buildings connect, in world coordinates.

use serde::Serialize;

use crate::config::{PortKind, building};
use crate::grid::{DX, DY};
use crate::types::{Dir, MachineType};

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
pub struct Port {
    pub kind: PortKind,
    /// the cell inside the building
    pub x: i32,
    pub y: i32,
    /// the edge of that cell the port is on
    pub side: Dir,
    /// the neighbouring cell outside, where a belt or line must be
    pub ox: i32,
    pub oy: i32,
}

/// A machine's ports in world coordinates, rotated with the machine.
pub fn ports_of(ty: MachineType, mx: i32, my: i32, dir: Dir) -> Vec<Port> {
    let def = building(ty);
    let s = def.size;
    let turns = (dir as i32 - 1 + 4) % 4; // ports are defined facing east
    def.ports
        .iter()
        .map(|p| {
            let (mut x, mut y, mut side) = (p.x, p.y, p.side as i32);
            for _ in 0..turns {
                (x, y) = (s - 1 - y, x);
                side = (side + 1) % 4;
            }
            let (wx, wy) = (mx + x, my + y);
            Port {
                kind: p.kind,
                x: wx,
                y: wy,
                side: side as Dir,
                ox: wx + DX[side as usize],
                oy: wy + DY[side as usize],
            }
        })
        .collect()
}
