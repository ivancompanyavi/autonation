//! Directions and footprints on the grid.

use crate::types::Dir;

pub const DX: [i32; 4] = [0, 1, 0, -1];
pub const DY: [i32; 4] = [-1, 0, 1, 0];

pub fn opposite(d: Dir) -> Dir {
    (d + 2) % 4
}

pub fn rotate_cw(d: Dir) -> Dir {
    (d + 1) % 4
}

/// Cells just outside side `side` of a size×size footprint at (x, y).
pub fn side_cells(x: i32, y: i32, size: i32, side: Dir) -> Vec<(i32, i32)> {
    (0..size)
        .map(|i| match side {
            0 => (x + i, y - 1),
            1 => (x + size, y + i),
            2 => (x + i, y + size),
            _ => (x - 1, y + i),
        })
        .collect()
}

/// Which side of a size×size footprint at (x, y) the outside cell (cx, cy) touches, or None.
pub fn side_of(x: i32, y: i32, size: i32, cx: i32, cy: i32) -> Option<Dir> {
    let in_x = cx >= x && cx < x + size;
    let in_y = cy >= y && cy < y + size;
    if in_x && cy == y - 1 {
        Some(0)
    } else if in_y && cx == x + size {
        Some(1)
    } else if in_x && cy == y + size {
        Some(2)
    } else if in_y && cx == x - 1 {
        Some(3)
    } else {
        None
    }
}

/// JavaScript's Math.round: halves round up (towards +∞), unlike f64::round.
pub fn js_round(x: f64) -> f64 {
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}
