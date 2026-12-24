//! The player on foot (first person, the main view) and the overhead camera (a debug and
//! screenshot view). Both are client state, never saved in the game.

use std::f32::consts::FRAC_PI_2;

use glam::{EulerRot, Quat, Vec2, Vec3};

use crate::place::{cell_on, floor_of, level_at};
use crate::room::{self, Deeds};

pub const EYE_HEIGHT: f32 = 1.7;
pub const RADIUS: f32 = 0.35;
const WALK_SPEED: f32 = 6.0;
const SPRINT_SPEED: f32 = 12.0;
/// It lifts the feet 1.5 m. What the library models note as solid is higher than that (`OVER_A_JUMP` in their
/// `kit.py`): change both together.
const JUMP_SPEED: f32 = 7.75;
const GRAVITY: f32 = 20.0;
/// On the scooter: twice as fast as running, once it has got going, which takes this many seconds.
pub const RIDE_SPEED: f32 = 2.0 * SPRINT_SPEED;
const RIDE_START: f32 = 0.8;
/// The longest step (metres) that can't go through a wall.
const LONGEST_STEP: f32 = 0.3;
/// A building this tall is not jumped onto, though the feet get higher: one would come down inside it.
const TOO_TALL: f32 = 1.0;
/// The highest step up that is taken without a jump, and down without a fall.
const STEP: f32 = 0.6;
/// Radians per pixel of mouse movement.
const SENSITIVITY: Vec2 = Vec2::new(0.0025, 0.002);
/// A real hand never moves this many pixels in one frame: browsers sometimes report one huge
/// jump right after the pointer is captured.
const MAX_MOUSE_JUMP: f32 = 250.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Player {
    pub feet: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub vy: f32,
    /// how fast the scooter goes, metres a second
    pub rolling: f32,
}

/// Look rotation: yaw around Y, then pitch around X (the camera looks down -Z).
pub fn rotation(yaw: f32, pitch: f32) -> Quat {
    Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0)
}

impl Player {
    pub fn at(feet: Vec3, yaw: f32, pitch: f32) -> Player {
        Player { feet, yaw, pitch, vy: 0.0, rolling: 0.0 }
    }

    pub fn eye(&self) -> Vec3 {
        self.feet + Vec3::Y * EYE_HEIGHT
    }

    pub fn forward(&self) -> Vec3 {
        rotation(self.yaw, self.pitch) * Vec3::NEG_Z
    }

    pub fn look(&mut self, delta: Vec2) {
        if delta == Vec2::ZERO || delta.length() > MAX_MOUSE_JUMP {
            return;
        }
        self.yaw -= delta.x * SENSITIVITY.x;
        self.pitch = (self.pitch - delta.y * SENSITIVITY.y).clamp(-FRAC_PI_2 + 0.05, FRAC_PI_2 - 0.05);
    }

    /// Height of the floor under the player's feet.
    pub fn ground(&self) -> f32 {
        room::ground_at(Vec2::new(self.feet.x, self.feet.z), self.feet.y + STEP)
    }

    /// The feet are on the floor, not in the air.
    pub fn grounded(&self) -> bool {
        self.feet.y <= self.ground()
    }

    /// One frame of walking: `wish` is (strafe right, forward) in -1..1. `solid` gives the height
    /// of what stands on a cell, if anything blocks it; the buildings' walls and props block too, and the
    /// doors of those that `deeds` say are not ours.
    pub fn walk(&mut self, dt: f32, wish: Vec2, sprint: bool, jump: bool, deeds: Deeds, solid: impl Fn(i32, i32) -> Option<f32>) {
        self.rolling = 0.0;
        self.go(dt.min(0.05), wish, if sprint { SPRINT_SPEED } else { WALK_SPEED }, jump, deeds, &solid);
    }

    /// The same on the scooter: it gathers speed, and stops when nobody asks it to go on.
    pub fn ride(&mut self, dt: f32, wish: Vec2, jump: bool, deeds: Deeds, solid: impl Fn(i32, i32) -> Option<f32>) {
        let dt = dt.min(0.05);
        self.rolling = if wish == Vec2::ZERO { 0.0 } else { (self.rolling + RIDE_SPEED * dt / RIDE_START).clamp(WALK_SPEED, RIDE_SPEED) };
        let steps = (self.rolling * dt / LONGEST_STEP).ceil().max(1.0);
        for i in 0..steps as u32 {
            self.go(dt / steps, wish, self.rolling, jump && i == 0, deeds, &solid);
        }
    }

    fn go(&mut self, dt: f32, wish: Vec2, speed: f32, jump: bool, deeds: Deeds, solid: &impl Fn(i32, i32) -> Option<f32>) {
        let forward = Vec2::new(-self.yaw.sin(), -self.yaw.cos());
        let right = Vec2::new(-forward.y, forward.x);
        let step = (forward * wish.y + right * wish.x).normalize_or_zero() * speed * dt;

        let standing = self.grounded();
        if jump && standing {
            self.vy = JUMP_SPEED;
        }
        self.vy -= GRAVITY * dt;
        self.feet.y = (self.feet.y + self.vy * dt).max(self.ground());

        // One axis at a time, so the player slides along walls.
        let feet_y = self.feet.y;
        let mut p = Vec2::new(self.feet.x, self.feet.z);
        for axis in 0..2 {
            let mut next = p;
            next[axis] += step[axis];
            if !blocked(next, feet_y, solid) && !room::blocked(next, feet_y, RADIUS, deeds) && (room::within(next, RADIUS) || !room::within(p, RADIUS)) {
                p = next;
            }
        }
        if !room::within(p, RADIUS) {
            let (lo, hi) = room::bounds();
            p = p.clamp(lo + RADIUS, hi - RADIUS);
        }
        self.feet.x = p.x;
        self.feet.z = p.y;
        // Up and down stairs the feet stay on the steps.
        let ground = self.ground();
        if self.vy <= 0.0 && (self.feet.y < ground || standing && self.feet.y - ground < STEP) {
            self.feet.y = ground;
        }
        if self.feet.y <= ground {
            self.vy = 0.0;
        }
    }

    /// The grid cells the player's body covers (the build tool won't build on them).
    pub fn body_cells(&self) -> Vec<(i32, i32)> {
        body_on(Vec2::new(self.feet.x, self.feet.z), self.feet.y)
    }
}

/// The cells a body at `p` covers, on the storey its feet are on.
fn body_on(p: Vec2, feet_y: f32) -> Vec<(i32, i32)> {
    let level = level_at(feet_y);
    let mut cells: Vec<(i32, i32)> =
        [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].iter().filter_map(|&(x, z)| cell_on(level, p + Vec2::new(x, z) * RADIUS)).collect();
    cells.dedup();
    cells
}

/// Would a player standing at `p` overlap something solid taller than their feet, or than they may jump over?
pub fn blocked(p: Vec2, feet_y: f32, solid: &impl Fn(i32, i32) -> Option<f32>) -> bool {
    let over = feet_y - floor_of(level_at(feet_y));
    body_on(p, feet_y).into_iter().any(|(x, y)| solid(x, y).is_some_and(|h| h >= TOO_TALL || over < h))
}

/// The overhead camera: it orbits `focus`, a point on the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Overhead {
    pub focus: Vec3,
    pub yaw: f32,
    /// angle down from the horizon
    pub pitch: f32,
    pub distance: f32,
}

pub const MIN_DISTANCE: f32 = 12.0;
pub const MAX_DISTANCE: f32 = 440.0;

impl Overhead {
    pub fn rotation(&self) -> Quat {
        rotation(self.yaw, -self.pitch)
    }

    pub fn eye(&self) -> Vec3 {
        self.focus - self.rotation() * Vec3::NEG_Z * self.distance
    }

    /// Pan with `wish` (right, forward), rotate with `turn`, zoom with `zoom` wheel steps.
    pub fn control(&mut self, dt: f32, wish: Vec2, turn: f32, zoom: f32, bounds: (Vec2, Vec2)) {
        let dt = dt.min(0.05);
        let forward = Vec2::new(-self.yaw.sin(), -self.yaw.cos());
        let right = Vec2::new(-forward.y, forward.x);
        let step = (forward * wish.y + right * wish.x).normalize_or_zero() * self.distance * 1.1 * dt;
        let f = (Vec2::new(self.focus.x, self.focus.z) + step).clamp(bounds.0, bounds.1);
        self.focus = Vec3::new(f.x, self.focus.y, f.y);
        self.yaw += turn * 1.6 * dt;
        if zoom != 0.0 {
            let k = (1.0 - zoom.signum() * 0.12).powf(zoom.abs().min(3.0));
            self.distance = (self.distance * k).clamp(MIN_DISTANCE, MAX_DISTANCE);
        }
    }

    /// Frame the rectangle `lo..hi` (metres, on one floor) from above.
    pub fn frame(lo: Vec3, hi: Vec3) -> Overhead {
        Overhead {
            focus: (lo + hi) / 2.0,
            yaw: 0.0,
            pitch: 1.1,
            distance: ((hi - lo).max_element() * 1.1).clamp(MIN_DISTANCE, MAX_DISTANCE),
        }
    }
}
