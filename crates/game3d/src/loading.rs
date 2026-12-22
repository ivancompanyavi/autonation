//! The loading screen (`autonation_client::loading` says what is on it). It covers the window until every model
//! is there with its pictures and what the first view needs has been prepared for the graphics card, so
//! the game doesn't open on a half-empty room that stutters. The game stands still behind it.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use autonation_client::loading::{LoadingScreen, Progress, loading_screen};
use bevy::asset::RecursiveDependencyLoadState;
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy::render::render_resource::PipelineCache;
use bevy::render::{Render, RenderApp, RenderSystems};

use crate::ParamsRes;
use crate::still::Areas;
use crate::theme::{self, DIM, FAINT, Face, LIGHT, Skin, YELLOW, bar};
use crate::world::Models;

pub struct LoadingPlugin;

impl Plugin for LoadingPlugin {
    fn build(&self, app: &mut App) {
        // pictures wait by themselves (`shot`), without anything in front
        let covered = app.world().get_resource::<ParamsRes>().is_none_or(|p| p.0.capture.is_none());
        if !covered {
            return;
        }
        let shaders = Shaders::default();
        app.insert_resource(Loading { since: Instant::now(), shown: None, calm: 0 })
            .insert_resource(shaders.clone())
            .add_systems(PostStartup, spawn)
            .add_systems(Update, update.run_if(resource_exists::<Loading>));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.insert_resource(shaders).add_systems(Render, count_shaders.in_set(RenderSystems::Cleanup));
        }
    }
}

/// There while the game loads.
#[derive(Resource)]
pub struct Loading {
    since: Instant,
    shown: Option<LoadingScreen>,
    /// frames in a row with nothing left to prepare
    calm: u32,
}

/// The game may run.
pub fn over(loading: Option<Res<Loading>>) -> bool {
    loading.is_none()
}

/// A shader is asked for by the first frame that needs it, and one shader leads to the next.
const CALM: u32 = 4;
/// Seconds after which the game opens anyway: a file that is missing must not lock the player out.
const PATIENCE: f32 = 60.0;

/// Shaders still being prepared: counted where they are made.
#[derive(Resource, Clone, Default)]
struct Shaders(Arc<AtomicUsize>);

fn count_shaders(shaders: Res<Shaders>, cache: Res<PipelineCache>) {
    shaders.0.store(cache.waiting_pipelines().count(), Ordering::Relaxed);
}

#[derive(Component)]
struct Cover;

fn spawn(mut commands: Commands) {
    commands.spawn((
        Cover,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(Color::srgb(0.055, 0.065, 0.078)),
        // in front of everything, windows too
        GlobalZIndex(100),
    ));
}

#[allow(clippy::too_many_arguments)]
fn update(
    mut commands: Commands,
    mut loading: ResMut<Loading>,
    models: Res<Models>,
    areas: Option<Res<Areas>>,
    shaders: Res<Shaders>,
    server: Res<AssetServer>,
    skin: Res<Skin>,
    cover: Single<Entity, With<Cover>>,
) {
    let settled = |s: RecursiveDependencyLoadState| matches!(s, RecursiveDependencyLoadState::Loaded | RecursiveDependencyLoadState::Failed(_));
    let (there, all) = models.count(|id| settled(server.recursive_dependency_load_state(id)));
    let loaded = there == all;
    // started without its assets there is nothing to play: better to say so than to open an empty world
    if loaded && models.count(|id| server.recursive_dependency_load_state(id).is_failed()).0 == all {
        panic!("the game's files are missing: its \"assets\" folder must be next to the program");
    }
    let waits = shaders.0.load(Ordering::Relaxed) > 0 || areas.is_some_and(|a| !a.at_rest());
    loading.calm = if loaded && !waits { loading.calm + 1 } else { 0 };
    let seconds = loading.since.elapsed().as_secs_f32();
    if loaded && loading.shown.as_ref().is_none_or(|s| !s.warming_up) {
        info!("models loaded after {seconds:.1} s");
    }
    if loading.calm >= CALM || seconds > PATIENCE {
        info!("ready to play after {seconds:.1} s");
        crate::signal_ready("play");
        commands.entity(*cover).despawn();
        commands.remove_resource::<Loading>();
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    let seed = std::process::id() as usize;
    #[cfg(target_arch = "wasm32")]
    let seed = (js_sys::Math::random() * 1e6) as usize;
    let screen = loading_screen(Progress { models: there, all, warming_up: loaded }, seconds, seed);
    if loading.shown.as_ref() == Some(&screen) {
        return;
    }
    commands.entity(*cover).despawn_related::<Children>().with_children(|w| draw(w, &skin, &screen));
    loading.shown = Some(screen);
}

fn draw(w: &mut ChildSpawnerCommands, skin: &Skin, s: &LoadingScreen) {
    w.spawn(Node { width: px(460), ..theme::column(16.0) }).with_children(|c| {
        c.spawn(skin.text(s.title.to_uppercase(), 64.0, Face::Sign, LIGHT));
        bar(c, s.share, 6.0, YELLOW);
        c.spawn(skin.text(s.says, 17.0, Face::Body, DIM));
    });
    w.spawn(Node { position_type: PositionType::Absolute, right: px(18), bottom: px(14), ..default() })
        .with_child(skin.text(s.version.clone(), 13.0, Face::Body, FAINT));
}
