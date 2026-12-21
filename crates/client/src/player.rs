//! The player on foot (first person, the main view) and the overhead camera (a debug and
//! screenshot view). Both are client state, never saved in the game.

use std::f32::consts::FRAC_PI_2;

use glam::{EulerRot, Quat, Vec2, Vec3};

use crate::models::CELL;
use crate::room;

pub const EYE_HEIGHT: f32 = 1.7;
pub const RADIUS: f32 = 0.35;
const WALK_SPEED: f32 = 6.0;
const SPRINT_SPEED: f32 = 12.0;
const JUMP_SPEED: f32 = 6.5;
const GRAVITY: f32 = 20.0;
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
}

/// Look rotation: yaw around Y, then pitch around X (the camera looks down -Z).
pub fn rotation(yaw: f32, pitch: f32) -> Quat {
    Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0)
}

impl Player {
    pub fn at(feet: Vec3, yaw: f32, pitch: f32) -> Player {
        Player { feet, yaw, pitch, vy: 0.0 }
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

    /// One frame of walking: `wish` is (strafe right, forward) in -1..1. `solid` gives the height
    /// of what stands on a cell, if anything blocks it; the Garage's walls and props block too.
    /// `bounds` are the corners of the ground the player may walk on, in metres.
    pub fn walk(&mut self, dt: f32, wish: Vec2, sprint: bool, jump: bool, bounds: (Vec2, Vec2), solid: impl Fn(i32, i32) -> Option<f32>) {
        let dt = dt.min(0.05);
        let speed = if sprint { SPRINT_SPEED } else { WALK_SPEED };
        let forward = Vec2::new(-self.yaw.sin(), -self.yaw.cos());
        let right = Vec2::new(-forward.y, forward.x);
        let step = (forward * wish.y + right * wish.x).normalize_or_zero() * speed * dt;

        if jump && self.feet.y <= 0.0 {
            self.vy = JUMP_SPEED;
        }
        self.vy -= GRAVITY * dt;
        self.feet.y = (self.feet.y + self.vy * dt).max(0.0);
        if self.feet.y <= 0.0 {
            self.vy = 0.0;
        }

        // One axis at a time, so the player slides along walls.
        let feet_y = self.feet.y;
        let mut p = Vec2::new(self.feet.x, self.feet.z);
        for axis in 0..2 {
            let mut next = p;
            next[axis] += step[axis];
            if !blocked(next, feet_y, &solid) && !room::blocked(next, feet_y, RADIUS) {
                p = next;
            }
        }
        p = p.clamp(bounds.0 + RADIUS, bounds.1 - RADIUS);
        self.feet.x = p.x;
        self.feet.z = p.y;
    }

    /// The grid cells the player's body covers (the build tool won't build on them).
    pub fn body_cells(&self) -> Vec<(i32, i32)> {
        let p = Vec2::new(self.feet.x, self.feet.z);
        let lo = ((p - RADIUS) / CELL).floor();
        let hi = ((p + RADIUS) / CELL).floor();
        (lo.y as i32..=hi.y as i32).flat_map(|z| (lo.x as i32..=hi.x as i32).map(move |x| (x, z))).collect()
    }
}

/// Would a player standing at `p` overlap something solid taller than their feet?
pub fn blocked(p: Vec2, feet_y: f32, solid: &impl Fn(i32, i32) -> Option<f32>) -> bool {
    let lo = ((p - RADIUS) / CELL).floor();
    let hi = ((p + RADIUS) / CELL).floor();
    for cz in lo.y as i32..=hi.y as i32 {
        for cx in lo.x as i32..=hi.x as i32 {
            if solid(cx, cz).is_some_and(|h| feet_y < h) {
                return true;
            }
        }
    }
    false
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
    pub fn control(&mut self, dt: f32, wish: Vec2, turn: f32, zoom: f32, bounds: Vec2) {
        let dt = dt.min(0.05);
        let forward = Vec2::new(-self.yaw.sin(), -self.yaw.cos());
        let right = Vec2::new(-forward.y, forward.x);
        let step = (forward * wish.y + right * wish.x).normalize_or_zero() * self.distance * 1.1 * dt;
        let f = (Vec2::new(self.focus.x, self.focus.z) + step).clamp(Vec2::ZERO, bounds);
        self.focus = Vec3::new(f.x, 0.0, f.y);
        self.yaw += turn * 1.6 * dt;
        if zoom != 0.0 {
            let k = (1.0 - zoom.signum() * 0.12).powf(zoom.abs().min(3.0));
            self.distance = (self.distance * k).clamp(MIN_DISTANCE, MAX_DISTANCE);
        }
    }

    /// Frame the rectangle `lo..hi` (metres, on the ground) from above.
    pub fn frame(lo: Vec2, hi: Vec2) -> Overhead {
        Overhead {
            focus: Vec3::new((lo.x + hi.x) / 2.0, 0.0, (lo.y + hi.y) / 2.0),
            yaw: 0.0,
            pitch: 1.1,
            distance: ((hi - lo).max_element() * 1.1).clamp(MIN_DISTANCE, MAX_DISTANCE),
        }
    }
}
