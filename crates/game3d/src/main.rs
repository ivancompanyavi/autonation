//! Autonation in first person: a thin Bevy adapter. It reads input, runs
//! `autonation_client::Game` and draws what it reports. No game rule, number or wording lives
//! here, so a Bevy upgrade only touches this crate.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod audio;
mod cinema;
#[cfg(not(target_arch = "wasm32"))]
mod crash;
#[cfg(not(target_arch = "wasm32"))]
mod files;
mod gauge;
mod display;
mod hud;
#[cfg(not(target_arch = "wasm32"))]
mod icon;
mod input;
mod loading;
mod lobby;
mod look;
mod menus;
mod motion;
mod outdoors;
mod panels;
mod room;
mod row;
#[cfg(not(target_arch = "wasm32"))]
mod shot;
#[cfg(not(target_arch = "wasm32"))]
mod soak;
mod still;
mod talk;
mod theme;
mod touch;
mod world;

use autonation_client::capture::{self, Params};
use autonation_client::Game;
use autonation_client::settings::Quality;
use bevy::prelude::*;
use bevy::window::WindowResolution;

#[derive(Resource)]
pub struct GameRes(pub Game);

#[derive(Resource)]
pub struct ParamsRes(pub Params);

/// Threads for getting ready, made before the engine makes its own.
#[cfg(not(target_arch = "wasm32"))]
fn loading_threads() {
    let cores = bevy::tasks::available_parallelism();
    let pool = |threads: usize, name: &str| bevy::tasks::TaskPoolBuilder::new().num_threads(threads).thread_name(name.into());
    // Room for loading models: while one waits for its textures the engine starts the next on top of it, so
    // with every model of the campus asked for at once the usual 2 MB per thread overflow.
    bevy::tasks::IoTaskPool::get_or_init(|| pool((cores / 4).clamp(1, 4), "IO Task Pool").stack_size(32 << 20).build());
    // Shaders are most of what the game waits for at the start, and the engine gives them a quarter of the
    // processor. Once it plays there is little for these threads to do, so they can be as many as there are cores.
    bevy::tasks::AsyncComputeTaskPool::get_or_init(|| pool(cores.clamp(1, 12), "Async Compute Task Pool").build());
}

fn main() -> AppExit {
    #[cfg(not(target_arch = "wasm32"))]
    {
        crash::watch();
        loading_threads();
    }
    let params = Params::read(lookup);
    let mut game = capture::start(&params);
    game.desktop = cfg!(not(target_arch = "wasm32"));
    let mut app = App::new();
    let plugins = DefaultPlugins.build();
    #[cfg(not(target_arch = "wasm32"))]
    let plugins = plugins.set(bevy::render::RenderPlugin { synchronous_pipeline_compilation: shot::wanted() || gauge::measuring(), ..default() }).set(bevy::log::LogPlugin {
        custom_layer: crash::log_layer,
        ..default()
    });
    app.add_plugins(plugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Autonation".into(),
                canvas: Some("#bevy".into()),
                fit_canvas_to_parent: true,
                prevent_default_event_handling: true,
                resolution: window_size(),
                ..default()
            }),
            ..default()
        }).set(AssetPlugin {
            // our files have no settings files beside them: don't ask the web server for each
            meta_check: bevy::asset::AssetMetaCheck::Never,
            ..default()
        }))
        .insert_resource(GameRes(game))
        .insert_resource(ParamsRes(params))
        .add_plugins((
            look::LookPlugin,
            room::RoomPlugin,
            row::RowPlugin,
            lobby::LobbyPlugin,
            outdoors::OutdoorsPlugin,
            still::StillPlugin,
            input::InputPlugin,
            display::DisplayPlugin,
            world::WorldPlugin,
            motion::MotionPlugin,
            (hud::HudPlugin, cinema::CinemaPlugin),
            touch::TouchPlugin,
            audio::AudioPlugin,
            gauge::GaugePlugin,
            loading::LoadingPlugin,
        ))
        .add_systems(Startup, spawn_camera)
        .add_systems(Update, place_camera.after(input::FrameSet).before(world::DrawSet))
        .configure_sets(Update, world::DrawSet.after(input::FrameSet));
    #[cfg(not(target_arch = "wasm32"))]
    app.add_plugins((shot::ShotPlugin, soak::SoakPlugin, crash::CrashPlugin, icon::IconPlugin));
    let exit = app.run();
    #[cfg(not(target_arch = "wasm32"))]
    crash::check(&exit);
    exit
}

/// `size=1920x1080`, or a window that fits most screens. On the web it starts at the size of the page:
/// anything bigger first draws a few frames at that size, which on a phone takes most of its memory.
fn window_size() -> WindowResolution {
    let asked = lookup("size").and_then(|s| {
        let (w, h) = s.split_once('x')?;
        Some(WindowResolution::new(w.parse().ok()?, h.parse().ok()?))
    });
    asked.or_else(page_size).unwrap_or(WindowResolution::new(1280, 720))
}

/// The page's size in its own pixels: Bevy multiplies the starting size by the pixel ratio itself.
#[cfg(target_arch = "wasm32")]
fn page_size() -> Option<WindowResolution> {
    let page = web_sys::window()?;
    let (w, h) = (page.inner_width().ok()?.as_f64()?, page.inner_height().ok()?.as_f64()?);
    Some(WindowResolution::new(w.max(1.0) as u32, h.max(1.0) as u32))
}

#[cfg(not(target_arch = "wasm32"))]
fn page_size() -> Option<WindowResolution> {
    None
}

/// A phone: its browser reloads the page, over and over, when the game takes too much memory. Phones
/// pack three real pixels into each page pixel; computers and most tablets have two at most.
#[cfg(target_arch = "wasm32")]
pub fn on_a_phone() -> bool {
    web_sys::window().is_some_and(|w| w.device_pixel_ratio() > 2.0)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn on_a_phone() -> bool {
    false
}

#[derive(Component)]
pub struct MainCamera;

fn spawn_camera(mut commands: Commands) {
    let mut camera = commands.spawn((
        Camera3d::default(),
        Projection::from(PerspectiveProjection { fov: 70f32.to_radians(), far: outdoors::HORIZON, ..default() }),
        MainCamera,
        Transform::default(),
        look::lens(),
    ));
    look::air_and_corners(&mut camera, &Quality::High.look());
}

/// Metres in one frame that nobody walks: the view has changed.
#[cfg(not(target_arch = "wasm32"))]
const CUT: f32 = 4.0;

fn place_camera(
    game: Res<GameRes>,
    mut camera: Single<(&mut Transform, &mut Projection), With<MainCamera>>,
    #[cfg(not(target_arch = "wasm32"))] mut past: Single<&mut bevy::anti_alias::taa::TemporalAntiAliasing, With<MainCamera>>,
) {
    let (eye, rot) = game.0.camera();
    let (t, proj) = &mut *camera;
    // to the map and back, or the next shot of the opening: what the last frames showed says nothing about this one
    #[cfg(not(target_arch = "wasm32"))]
    if t.translation.distance(eye) > CUT || game.0.scene.as_ref().is_some_and(|s| s.cut()) {
        past.reset = true;
    }
    t.translation = eye;
    t.rotation = rot;
    let fov = game.0.fov().to_radians();
    if let Projection::Perspective(p) = &mut **proj
        && (p.fov - fov).abs() > 1e-3
    {
        p.fov = fov;
    }
}

#[cfg(target_arch = "wasm32")]
pub fn lookup(key: &str) -> Option<String> {
    let search = web_sys::window()?.location().search().ok()?;
    web_sys::UrlSearchParams::new_with_str(&search).ok()?.get(key)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn lookup(key: &str) -> Option<String> {
    let prefix = format!("--{key}=");
    std::env::args().find_map(|a| a.strip_prefix(&prefix).map(str::to_string))
}

/// Frames to draw before a picture is taken: `settle=<frames>`, or what the caller needs.
pub fn settle(default: u32) -> u32 {
    lookup("settle").and_then(|n| n.parse().ok()).unwrap_or(default).max(1)
}

/// Tells the screenshot script the frame is ready (web: the page title).
pub fn signal_ready(view: &str) {
    #[cfg(target_arch = "wasm32")]
    if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
        // the tab of somebody who plays keeps its name
        if view == "play" {
            if let Some(page) = doc.document_element() {
                let _ = page.set_attribute("data-ready", view);
            }
        } else {
            doc.set_title(&format!("ready:{view}"));
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    info!("ready:{view}");
}
