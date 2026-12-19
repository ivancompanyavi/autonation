//! Two ways to look at the factory. Overhead (the default, Ivan's pick on 2026-12-18): a
//! strategy camera you pan, rotate and zoom, building with the mouse cursor. Walk: first
//! person with mouse look, WASD, sprint, jump and collision with solid buildings.
//! Cameras and the player's position are client state, not sim state.

use std::f32::consts::FRAC_PI_2;

use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions};
use spike_sim::config::{CELL_METRES, MAP_DEPTH, MAP_WIDTH};

use crate::SimRes;
use crate::look::PAPER_SKY;
use crate::params::Params;

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ViewMode>()
            .init_resource::<Grab>()
            .add_systems(Startup, spawn_player)
            .add_systems(
                Update,
                (grab_cursor, switch_view, look, walk, overhead_controls, crate::touch::read_touches, place_camera).chain().in_set(PlayerSet),
            );
    }
}

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct PlayerSet;

/// Set on the frame a click captured the mouse, so that click does not also build.
#[derive(Resource, Default)]
pub struct Grab {
    pub just_grabbed: bool,
}

pub const EYE_HEIGHT: f32 = 1.7;
const RADIUS: f32 = 0.4;
const WALK_SPEED: f32 = 6.0;
const SPRINT_SPEED: f32 = 12.0;
const JUMP_SPEED: f32 = 6.5;
const GRAVITY: f32 = 20.0;
const MAX_MOUSE_JUMP: f32 = 250.0;
const SENSITIVITY: Vec2 = Vec2::new(0.0025, 0.002);

#[derive(Component)]
pub struct Player {
    pub feet: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    vy: f32,
}

#[derive(Component)]
pub struct MainCamera;

#[derive(Resource, Default, PartialEq, Eq, Clone, Copy, Debug)]
pub enum ViewMode {
    /// Strategy camera above the factory.
    #[default]
    Overhead,
    /// First person, on foot.
    Walk,
}

/// The strategy camera: it orbits `focus` (a point on the ground).
#[derive(Component)]
pub struct Overhead {
    pub focus: Vec3,
    pub yaw: f32,
    /// Angle down from the horizon.
    pub pitch: f32,
    pub distance: f32,
}

pub const MIN_DISTANCE: f32 = 12.0;
pub const MAX_DISTANCE: f32 = 180.0;
const MIN_PITCH: f32 = 0.35;
const MAX_PITCH: f32 = 1.45;

/// Where things start, or a named camera spot for screenshots (`?capture=<name>`), in metres.
pub enum Viewpoint {
    Walk { feet: Vec3, yaw: f32, pitch: f32 },
    Overhead { focus: Vec3, yaw: f32, pitch: f32, distance: f32 },
    /// Overhead, framing everything that is built.
    WholeFactory,
}

pub fn viewpoint(name: &str) -> Option<Viewpoint> {
    let c = CELL_METRES;
    Some(match name {
        // Over the sample line, the default start.
        "overhead" => Viewpoint::Overhead { focus: Vec3::new(24.0 * c, 0.0, 24.0 * c), yaw: 0.35, pitch: 0.85, distance: 48.0 },
        // Close over the coder and reviewer.
        "overhead-close" => Viewpoint::Overhead { focus: Vec3::new(25.0 * c, 0.0, 23.5 * c), yaw: -0.5, pitch: 0.7, distance: 22.0 },
        // On foot: standing at the start of the sample line, looking down it.
        "entrance" => Viewpoint::Walk { feet: Vec3::new(11.0 * c, 0.0, 28.0 * c), yaw: -1.15, pitch: -0.12 },
        // On foot: close to the coder agent, belts and items in front.
        "coder" => Viewpoint::Walk { feet: Vec3::new(18.5 * c, 0.0, 25.6 * c), yaw: -0.76, pitch: -0.32 },
        "map" => Viewpoint::WholeFactory,
        _ => return None,
    })
}

fn spawn_player(mut commands: Commands, params: Res<Params>, sim: Res<SimRes>, mut mode: ResMut<ViewMode>) {
    let start = params.capture.as_deref().and_then(viewpoint).unwrap_or_else(|| viewpoint("overhead").unwrap());
    let mut player = Player { feet: Vec3::new(24.0, 0.0, 56.0), yaw: 0.0, pitch: 0.0, vy: 0.0 };
    let mut overhead = Overhead { focus: Vec3::new(48.0, 0.0, 48.0), yaw: 0.35, pitch: 0.85, distance: 48.0 };
    match start {
        Viewpoint::Walk { feet, yaw, pitch } => {
            *mode = ViewMode::Walk;
            player = Player { feet, yaw, pitch, vy: 0.0 };
        }
        Viewpoint::Overhead { focus, yaw, pitch, distance } => {
            *mode = ViewMode::Overhead;
            overhead = Overhead { focus, yaw, pitch, distance };
        }
        Viewpoint::WholeFactory => {
            *mode = ViewMode::Overhead;
            frame_factory(&sim, &mut overhead);
        }
    }
    commands.spawn(player);
    commands.spawn((
        Camera3d::default(),
        Projection::from(PerspectiveProjection { fov: 60f32.to_radians(), ..default() }),
        MainCamera,
        overhead,
        Transform::default(),
        DistanceFog {
            color: PAPER_SKY,
            falloff: FogFalloff::Linear { start: 120.0, end: 380.0 },
            ..default()
        },
    ));
}

/// Point the overhead camera at everything that is built.
pub fn frame_factory(sim: &SimRes, o: &mut Overhead) {
    let c = CELL_METRES;
    let mut lo = Vec2::splat(f32::MAX);
    let mut hi = Vec2::splat(f32::MIN);
    for e in &sim.0.state().entities {
        let size = spike_sim::config::def(e.kind).size as f32;
        lo = lo.min(Vec2::new(e.x as f32, e.z as f32) * c);
        hi = hi.max(Vec2::new(e.x as f32 + size, e.z as f32 + size) * c);
    }
    if lo.x > hi.x {
        lo = Vec2::ZERO;
        hi = Vec2::new(MAP_WIDTH as f32, MAP_DEPTH as f32) * c;
    }
    o.focus = ((lo + hi) / 2.0).extend(0.0).xzy();
    o.yaw = 0.0;
    o.pitch = 1.15;
    o.distance = ((hi - lo).max_element() * 1.05).clamp(MIN_DISTANCE, MAX_DISTANCE);
}

/// A click captures the mouse; Escape (or the browser) releases it.
fn grab_cursor(
    mut cursor: Single<&mut CursorOptions>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    params: Res<Params>,
    mode: Res<ViewMode>,
    mut grab: ResMut<Grab>,
) {
    grab.just_grabbed = false;
    if params.recording() {
        return;
    }
    if *mode != ViewMode::Walk {
        if cursor.grab_mode != CursorGrabMode::None {
            cursor.grab_mode = CursorGrabMode::None;
            cursor.visible = true;
        }
        return;
    }
    if mouse.just_pressed(MouseButton::Left) && cursor.grab_mode == CursorGrabMode::None {
        grab.just_grabbed = true;
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
    }
    if keys.just_pressed(KeyCode::Escape) {
        cursor.grab_mode = CursorGrabMode::None;
        cursor.visible = true;
    }
}

pub fn is_playing(cursor: &CursorOptions) -> bool {
    cursor.grab_mode != CursorGrabMode::None
}

/// V switches between overhead and walking; F frames the whole factory from above.
fn switch_view(
    keys: Res<ButtonInput<KeyCode>>,
    sim: Res<SimRes>,
    mut mode: ResMut<ViewMode>,
    mut player: Single<&mut Player>,
    mut overhead: Single<&mut Overhead>,
) {
    if keys.just_pressed(KeyCode::KeyV) {
        match *mode {
            ViewMode::Overhead => {
                // Drop in where the camera was looking, facing the same way.
                player.feet = Vec3::new(overhead.focus.x, 0.0, overhead.focus.z);
                player.yaw = overhead.yaw;
                player.pitch = -0.2;
                *mode = ViewMode::Walk;
            }
            ViewMode::Walk => {
                overhead.focus = Vec3::new(player.feet.x, 0.0, player.feet.z);
                overhead.yaw = player.yaw;
                *mode = ViewMode::Overhead;
            }
        }
    }
    if keys.just_pressed(KeyCode::KeyF) && *mode == ViewMode::Overhead {
        frame_factory(&sim, &mut overhead);
    }
}

/// WASD or arrows pan, Q/E rotate, the wheel zooms, a middle-button drag orbits.
fn overhead_controls(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    mode: Res<ViewMode>,
    params: Res<Params>,
    mut o: Single<&mut Overhead>,
) {
    if *mode != ViewMode::Overhead || params.recording() {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    let mut pan = Vec2::ZERO;
    for (k, d) in [
        (KeyCode::KeyW, Vec2::Y),
        (KeyCode::ArrowUp, Vec2::Y),
        (KeyCode::KeyS, -Vec2::Y),
        (KeyCode::ArrowDown, -Vec2::Y),
        (KeyCode::KeyD, Vec2::X),
        (KeyCode::ArrowRight, Vec2::X),
        (KeyCode::KeyA, -Vec2::X),
        (KeyCode::ArrowLeft, -Vec2::X),
    ] {
        if keys.pressed(k) {
            pan += d;
        }
    }
    let speed = o.distance * 1.1 * if keys.pressed(KeyCode::ShiftLeft) { 2.0 } else { 1.0 };
    let forward = Vec2::new(-o.yaw.sin(), -o.yaw.cos());
    let right = Vec2::new(-forward.y, forward.x);
    let step = (forward * pan.y + right * pan.x).normalize_or_zero() * speed * dt;
    let max = Vec2::new(MAP_WIDTH as f32, MAP_DEPTH as f32) * CELL_METRES;
    let f = (Vec2::new(o.focus.x, o.focus.z) + step).clamp(Vec2::ZERO, max);
    o.focus = Vec3::new(f.x, 0.0, f.y);
    if keys.pressed(KeyCode::KeyQ) {
        o.yaw += 1.6 * dt;
    }
    if keys.pressed(KeyCode::KeyE) {
        o.yaw -= 1.6 * dt;
    }
    if scroll.delta.y != 0.0 {
        let zoom = (1.0 - scroll.delta.y.signum() * 0.12).powf(scroll.delta.y.abs().min(3.0));
        o.distance = (o.distance * zoom).clamp(MIN_DISTANCE, MAX_DISTANCE);
    }
    if mouse.pressed(MouseButton::Middle) && motion.delta.length() < MAX_MOUSE_JUMP {
        o.yaw -= motion.delta.x * 0.005;
        o.pitch = (o.pitch + motion.delta.y * 0.004).clamp(MIN_PITCH, MAX_PITCH);
    }
}

fn look(motion: Res<AccumulatedMouseMotion>, cursor: Single<&CursorOptions>, mode: Res<ViewMode>, mut player: Single<&mut Player>) {
    if *mode != ViewMode::Walk {
        return;
    }
    // Browsers sometimes report one huge jump right after the pointer is captured or
    // clicked; a real hand never moves that far in one frame.
    if !is_playing(&cursor) || motion.delta == Vec2::ZERO || motion.delta.length() > MAX_MOUSE_JUMP {
        return;
    }
    player.yaw -= motion.delta.x * SENSITIVITY.x;
    player.pitch = (player.pitch - motion.delta.y * SENSITIVITY.y).clamp(-FRAC_PI_2 + 0.05, FRAC_PI_2 - 0.05);
}

fn walk(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    cursor: Single<&CursorOptions>,
    mode: Res<ViewMode>,
    sim: Res<SimRes>,
    mut player: Single<&mut Player>,
) {
    let dt = time.delta_secs().min(0.05);
    let mut wish = Vec2::ZERO;
    if is_playing(&cursor) && *mode == ViewMode::Walk {
        if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
            wish.y += 1.0;
        }
        if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
            wish.y -= 1.0;
        }
        if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) {
            wish.x += 1.0;
        }
        if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) {
            wish.x -= 1.0;
        }
        if keys.just_pressed(KeyCode::Space) && player.feet.y <= 0.0 {
            player.vy = JUMP_SPEED;
        }
    }
    let speed = if keys.pressed(KeyCode::ShiftLeft) { SPRINT_SPEED } else { WALK_SPEED };
    let forward = Vec2::new(-player.yaw.sin(), -player.yaw.cos());
    let right = Vec2::new(-forward.y, forward.x);
    let step = (forward * wish.y + right * wish.x).normalize_or_zero() * speed * dt;

    // Vertical: gravity down to the ground.
    player.vy -= GRAVITY * dt;
    player.feet.y = (player.feet.y + player.vy * dt).max(0.0);
    if player.feet.y <= 0.0 {
        player.vy = 0.0;
    }

    // Horizontal: one axis at a time so we slide along walls.
    let feet_y = player.feet.y;
    let mut p = Vec2::new(player.feet.x, player.feet.z);
    for axis in 0..2 {
        let mut next = p;
        next[axis] += step[axis];
        if !blocked(&sim, next, feet_y) {
            p = next;
        }
    }
    let max = Vec2::new(MAP_WIDTH as f32, MAP_DEPTH as f32) * CELL_METRES;
    p = p.clamp(Vec2::splat(RADIUS), max - RADIUS);
    player.feet.x = p.x;
    player.feet.z = p.y;
}

/// Would a player standing here overlap a solid building taller than their feet?
pub fn blocked(sim: &SimRes, p: Vec2, feet_y: f32) -> bool {
    let lo = ((p - RADIUS) / CELL_METRES).floor();
    let hi = ((p + RADIUS) / CELL_METRES).floor();
    for cz in lo.y as i32..=hi.y as i32 {
        for cx in lo.x as i32..=hi.x as i32 {
            if let Some(h) = sim.0.solid_height(cx, cz) {
                if feet_y < h {
                    return true;
                }
            }
        }
    }
    false
}

/// The cells the player's body covers, so the build tool won't build on them.
pub fn body_cells(feet: Vec3) -> impl Iterator<Item = (i32, i32)> {
    let p = Vec2::new(feet.x, feet.z);
    let lo = ((p - RADIUS) / CELL_METRES).floor();
    let hi = ((p + RADIUS) / CELL_METRES).floor();
    (lo.y as i32..=hi.y as i32).flat_map(move |z| (lo.x as i32..=hi.x as i32).map(move |x| (x, z)))
}

fn place_camera(
    mode: Res<ViewMode>,
    player: Single<&Player>,
    camera: Single<(&mut Transform, &Overhead), With<MainCamera>>,
) {
    let (mut t, o) = camera.into_inner();
    match *mode {
        ViewMode::Walk => {
            t.translation = player.feet + Vec3::Y * EYE_HEIGHT;
            t.rotation = Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0);
        }
        ViewMode::Overhead => {
            t.rotation = Quat::from_euler(EulerRot::YXZ, o.yaw, -o.pitch, 0.0);
            t.translation = o.focus - t.forward().as_vec3() * o.distance;
        }
    }
}
