//! Autonation in first person: a thin Bevy adapter. It reads input, runs
//! `autonation_client::Game` and draws what it reports. No game rule, number or wording lives
//! here, so a Bevy upgrade only touches this crate.

mod hud;
mod input;
mod look;
mod panels;
mod touch;
mod world;

use autonation_client::capture::{self, Params};
use autonation_client::{Game, View};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::window::WindowResolution;

#[derive(Resource)]
pub struct GameRes(pub Game);

#[derive(Resource)]
pub struct ParamsRes(pub Params);

fn main() {
    let params = Params::read(lookup);
    let game = capture::start(&params);
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Autonation".into(),
                canvas: Some("#bevy".into()),
                fit_canvas_to_parent: true,
                prevent_default_event_handling: true,
                resolution: WindowResolution::new(1280, 720),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(GameRes(game))
        .insert_resource(ParamsRes(params))
        .add_plugins((look::LookPlugin, input::InputPlugin, world::WorldPlugin, hud::HudPlugin, touch::TouchPlugin))
        .add_systems(Startup, spawn_camera)
        .add_systems(Update, place_camera.after(input::FrameSet).before(world::DrawSet))
        .configure_sets(Update, world::DrawSet.after(input::FrameSet))
        .run();
}

#[derive(Component)]
struct MainCamera;

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Projection::from(PerspectiveProjection { fov: 70f32.to_radians(), ..default() }),
        MainCamera,
        Transform::default(),
        DistanceFog { color: look::SKY, falloff: FogFalloff::Linear { start: 150.0, end: 840.0 }, ..default() },
        Bloom { intensity: 0.1, ..Bloom::NATURAL },
    ));
}

fn place_camera(game: Res<GameRes>, mut camera: Single<(&mut Transform, &mut Projection), With<MainCamera>>) {
    let (eye, rot) = game.0.camera();
    let (t, proj) = &mut *camera;
    t.translation = eye;
    t.rotation = rot;
    let fov = if game.0.view == View::Walk { 70f32 } else { 50f32 }.to_radians();
    if let Projection::Perspective(p) = &mut **proj
        && (p.fov - fov).abs() > 1e-3
    {
        p.fov = fov;
    }
}

#[cfg(target_arch = "wasm32")]
fn lookup(key: &str) -> Option<String> {
    let search = web_sys::window()?.location().search().ok()?;
    web_sys::UrlSearchParams::new_with_str(&search).ok()?.get(key)
}

#[cfg(not(target_arch = "wasm32"))]
fn lookup(key: &str) -> Option<String> {
    let prefix = format!("--{key}=");
    std::env::args().find_map(|a| a.strip_prefix(&prefix).map(str::to_string))
}

/// Tells the screenshot script the frame is ready (web: the page title).
pub fn signal_ready(view: &str) {
    #[cfg(target_arch = "wasm32")]
    if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
        doc.set_title(&format!("ready:{view}"));
    }
    #[cfg(not(target_arch = "wasm32"))]
    info!("ready:{view}");
}
