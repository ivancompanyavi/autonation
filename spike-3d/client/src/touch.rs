//! Touch controls for the overhead view, so the 3D build can be played on a phone or tablet.
//! One finger taps to build, or to select with the empty hand; with a building picked a drag
//! lays copies of it (a belt run), with the empty hand it pans; a long press removes; two fingers pan, pinch to zoom and twist to rotate.
//! Walking stays keyboard and mouse only. This only reads fingers and moves the camera; what
//! a tap does goes through the same build code as a mouse click.

use std::collections::HashSet;

use bevy::prelude::*;
use bevy::ui::{ComputedNode, UiGlobalTransform};
use spike_sim::config::{CELL_METRES, MAP_DEPTH, MAP_WIDTH};

use crate::build::Tool;
use crate::hud::TouchTarget;
use crate::params::Params;
use crate::player::{MAX_DISTANCE, MIN_DISTANCE, Overhead, ViewMode};

pub struct TouchPlugin;

impl Plugin for TouchPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TouchInput>();
    }
}

/// A finger that moves less than this (logical pixels) is a tap or a long press, not a drag.
const DRAG_SLOP: f32 = 12.0;
/// Seconds a finger must rest to remove what is under it.
const LONG_PRESS: f32 = 0.6;
/// Vertical field of view of the camera (Bevy's default), to turn pixels into metres.
const FOV_Y: f32 = std::f32::consts::FRAC_PI_4;

/// What the fingers asked for this frame, read by the build tool.
#[derive(Resource, Default)]
pub struct TouchInput {
    /// A finger has touched the screen at some point: show touch help and aim with fingers.
    pub seen: bool,
    /// Screen point to aim at (the last tap, long press or belt finger).
    pub aim: Option<Vec2>,
    /// A tap ended this frame: build there, or inspect with the empty hand.
    pub tap: bool,
    /// A long press fired this frame: remove what is there.
    pub remove: bool,
    /// One finger is laying belts.
    pub painting: bool,
    /// Belt painting started this frame.
    pub paint_started: bool,

    // Gesture bookkeeping.
    finger: Option<Finger>,
    /// Two-finger gesture: midpoint, spread and angle last frame.
    pair: Option<(Vec2, f32, f32)>,
    /// Fingers that went down on the HUD; the HUD handles them.
    on_hud: HashSet<u64>,
    /// Two fingers were used since the last time the screen was empty: no tap on release.
    multi: bool,
}

struct Finger {
    id: u64,
    down_at: f32,
    dragging: bool,
    pressed_long: bool,
}

pub fn read_touches(
    time: Res<Time>,
    touches: Res<Touches>,
    mode: Res<ViewMode>,
    params: Res<Params>,
    tool: Res<Tool>,
    window: Single<&Window>,
    hud: Query<(&ComputedNode, &UiGlobalTransform), With<TouchTarget>>,
    mut o: Single<&mut Overhead>,
    mut t: ResMut<TouchInput>,
) {
    t.tap = false;
    t.remove = false;
    t.paint_started = false;
    if params.recording() {
        return;
    }
    let scale = window.scale_factor();
    for touch in touches.iter_just_pressed() {
        t.seen = true;
        let p = touch.position() * scale;
        if hud.iter().any(|(node, tf)| node.contains_point(*tf, p)) {
            t.on_hud.insert(touch.id());
        }
    }
    let fingers: Vec<_> = touches.iter().filter(|f| !t.on_hud.contains(&f.id())).collect();
    let now = time.elapsed_secs();

    // Walking has no touch controls: just keep the bookkeeping clean.
    if *mode != ViewMode::Overhead {
        t.finger = None;
        t.pair = None;
        t.painting = false;
    } else if fingers.len() >= 2 {
        // Two fingers: pan with the midpoint, pinch to zoom, twist to rotate.
        t.multi = true;
        t.finger = None;
        t.painting = false;
        let (a, b) = (fingers[0].position(), fingers[1].position());
        let mid = (a + b) / 2.0;
        let spread = a.distance(b).max(1.0);
        let angle = (b - a).to_angle();
        if let Some((last_mid, last_spread, last_angle)) = t.pair {
            pan(&mut o, mid - last_mid, window.height());
            o.distance = (o.distance * last_spread / spread).clamp(MIN_DISTANCE, MAX_DISTANCE);
            let mut turn = angle - last_angle;
            if turn > std::f32::consts::PI {
                turn -= std::f32::consts::TAU;
            } else if turn < -std::f32::consts::PI {
                turn += std::f32::consts::TAU;
            }
            o.yaw += turn;
        }
        t.pair = Some((mid, spread, angle));
    } else if let Some(f) = fingers.first() {
        t.pair = None;
        if t.finger.as_ref().is_none_or(|g| g.id != f.id()) {
            t.finger = Some(Finger { id: f.id(), down_at: now, dragging: false, pressed_long: false });
        }
        // Holding a building, a drag lays copies; with the empty hand it pans.
        let building = tool.kind().is_some();
        let g = t.finger.as_mut().unwrap();
        let mut start_paint = false;
        let mut long = false;
        if !g.dragging && f.distance().length() > DRAG_SLOP && !g.pressed_long {
            g.dragging = true;
            start_paint = building;
        }
        if !g.dragging && !g.pressed_long && now - g.down_at > LONG_PRESS {
            g.pressed_long = true;
            long = true;
        }
        let dragging = g.dragging;
        if t.multi {
            // The second finger just lifted: wait for this one to lift too.
        } else if long {
            t.remove = true;
            t.aim = Some(f.position());
        } else if dragging && building {
            if start_paint {
                // Lay the first belt where the finger went down.
                t.aim = Some(f.start_position());
                t.paint_started = true;
            } else {
                t.aim = Some(f.position());
            }
            t.painting = true;
        } else if dragging {
            pan(&mut o, f.delta(), window.height());
        }
    } else {
        // No finger on the map: a finger that just lifted may be a tap.
        t.pair = None;
        t.painting = false;
        if let Some(g) = t.finger.take() {
            let lifted = touches.get_released(g.id);
            if let Some(f) = lifted
                && !g.dragging
                && !g.pressed_long
                && !t.multi
            {
                t.tap = true;
                t.aim = Some(f.position());
            }
        }
        if touches.iter().next().is_none() {
            t.multi = false;
        }
    }
    for f in touches.iter_just_released().chain(touches.iter_just_canceled()) {
        let id = f.id();
        t.on_hud.remove(&id);
    }
}

/// Drag the ground with the finger: the point under it stays under it.
fn pan(o: &mut Overhead, delta: Vec2, screen_height: f32) {
    if delta == Vec2::ZERO {
        return;
    }
    let metres_per_pixel = 2.0 * o.distance * (FOV_Y / 2.0).tan() / screen_height.max(1.0);
    let forward = Vec2::new(-o.yaw.sin(), -o.yaw.cos());
    let right = Vec2::new(-forward.y, forward.x);
    // Ground seen at an angle stretches along the view direction.
    let stretch = 1.0 / o.pitch.sin().max(0.3);
    let step = (-right * delta.x + forward * delta.y * stretch) * metres_per_pixel;
    let max = Vec2::new(MAP_WIDTH as f32, MAP_DEPTH as f32) * CELL_METRES;
    let f = (Vec2::new(o.focus.x, o.focus.z) + step).clamp(Vec2::ZERO, max);
    o.focus = Vec3::new(f.x, 0.0, f.y);
}
