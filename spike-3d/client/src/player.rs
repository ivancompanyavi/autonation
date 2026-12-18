//! First-person walking: mouse look, WASD, sprint, jump, collision with solid buildings.
//! Walking is presentation; the player's position is client state, not sim state.

use std::f32::consts::FRAC_PI_2;

use bevy::input::mouse::AccumulatedMouseMotion;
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
            .add_systems(Update, (grab_cursor, toggle_map, look, walk, place_camera).chain().in_set(PlayerSet));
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
    #[default]
    Walk,
    /// The map overview: the whole factory from above.
    Map,
}

/// Named camera spots for screenshots (`?capture=<name>`), in metres.
pub fn viewpoint(name: &str) -> Option<(ViewMode, Vec3, f32, f32)> {
    let c = CELL_METRES;
    Some(match name {
        // Standing at the start of the sample line, looking down it.
        "entrance" => (ViewMode::Walk, Vec3::new(11.0 * c, 0.0, 28.0 * c), -1.15, -0.12),
        // Close to the coder agent, belts and items in front.
        "coder" => (ViewMode::Walk, Vec3::new(18.5 * c, 0.0, 25.6 * c), -0.76, -0.32),
        // Beside the reviewer, its reject belt and the trash.
        "reviewer" => (ViewMode::Walk, Vec3::new(30.0 * c, 0.0, 28.5 * c), 0.64, -0.3),
        // Ship it, seen from the end of the line.
        "ship" => (ViewMode::Walk, Vec3::new(37.5 * c, 0.0, 20.0 * c), 2.16, -0.18),
        "map" => (ViewMode::Map, Vec3::ZERO, 0.0, 0.0),
        _ => return None,
    })
}

fn spawn_player(mut commands: Commands, params: Res<Params>, mut mode: ResMut<ViewMode>) {
    let (m, feet, yaw, pitch) = params
        .capture
        .as_deref()
        .and_then(viewpoint)
        .unwrap_or_else(|| viewpoint("entrance").unwrap());
    *mode = m;
    commands.spawn(Player { feet, yaw, pitch, vy: 0.0 });
    commands.spawn((
        Camera3d::default(),
        Projection::from(PerspectiveProjection { fov: 75f32.to_radians(), ..default() }),
        MainCamera,
        Transform::default(),
        DistanceFog {
            color: PAPER_SKY,
            falloff: FogFalloff::Linear { start: 60.0, end: 220.0 },
            ..default()
        },
    ));
}

/// A click captures the mouse; Escape (or the browser) releases it.
fn grab_cursor(
    mut cursor: Single<&mut CursorOptions>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    params: Res<Params>,
    mut grab: ResMut<Grab>,
) {
    grab.just_grabbed = false;
    if params.capture.is_some() {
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

fn toggle_map(keys: Res<ButtonInput<KeyCode>>, mut mode: ResMut<ViewMode>) {
    if keys.just_pressed(KeyCode::KeyM) || keys.just_pressed(KeyCode::Tab) {
        *mode = match *mode {
            ViewMode::Walk => ViewMode::Map,
            ViewMode::Map => ViewMode::Walk,
        };
    }
}

fn look(motion: Res<AccumulatedMouseMotion>, cursor: Single<&CursorOptions>, mut player: Single<&mut Player>) {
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
    sim: Res<SimRes>,
    player: Single<&Player>,
    mut camera: Single<&mut Transform, With<MainCamera>>,
) {
    match *mode {
        ViewMode::Walk => {
            camera.translation = player.feet + Vec3::Y * EYE_HEIGHT;
            camera.rotation = Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0);
        }
        ViewMode::Map => {
            // Frame everything that is built, from above and a little to the south.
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
            let centre = ((lo + hi) / 2.0).extend(0.0).xzy();
            let extent = (hi - lo).max_element().max(24.0);
            camera.translation = centre + Vec3::new(0.0, extent * 0.95, extent * 0.35);
            camera.look_at(centre, Vec3::Y);
        }
    }
}
