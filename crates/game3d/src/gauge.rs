//! Counts what is drawn, for the readout of F3. `--measure=<frames>` (native, with `--capture=<viewpoint>`)
//! opens the game at a viewpoint, lets the world run, writes what those frames took and what was in them to
//! the log, and quits: `tools/measure.sh` does it for a set of viewpoints, to compare two builds.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use autonation_client::frames::Load;
use bevy::camera::visibility::{CascadesVisibleEntities, CubemapVisibleEntities, VisibleEntities, VisibleMeshEntities};
use bevy::core_pipeline::core_3d::{AlphaMask3d, Opaque3d, Transparent3d};
use bevy::core_pipeline::prepass::{AlphaMask3dPrepass, Opaque3dPrepass};
use bevy::pbr::Shadow;
use bevy::prelude::*;
use bevy::render::render_phase::{BinnedPhaseItem, ViewBinnedRenderPhases, ViewSortedRenderPhases};
use bevy::render::{Render, RenderApp, RenderSystems};

use crate::still::Joined;
use crate::{GameRes, MainCamera};

pub struct GaugePlugin;

impl Plugin for GaugePlugin {
    fn build(&self, app: &mut App) {
        let orders = Orders::default();
        app.insert_resource(orders.clone()).add_systems(Last, count_pieces);
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.insert_resource(orders).add_systems(Render, count_orders.in_set(RenderSystems::Cleanup));
        }
        #[cfg(not(target_arch = "wasm32"))]
        measure::add(app);
    }
}

/// Draw calls of the last frame: counted where they are made, read by the game.
#[derive(Resource, Clone, Default)]
struct Orders(Arc<AtomicUsize>);

/// Pieces whose material and buffers match go out as one order.
fn binned<P: BinnedPhaseItem>(phases: Option<Res<ViewBinnedRenderPhases<P>>>) -> usize {
    let Some(phases) = phases else { return 0 };
    phases
        .values()
        .map(|p| {
            let alone: usize = p.unbatchable_meshes.values().map(|b| b.entities.len()).sum();
            p.multidrawable_meshes.len() + p.batchable_meshes.len() + alone + p.non_mesh_items.len()
        })
        .sum()
}

fn count_orders(
    orders: Res<Orders>,
    opaque: Option<Res<ViewBinnedRenderPhases<Opaque3d>>>,
    masked: Option<Res<ViewBinnedRenderPhases<AlphaMask3d>>>,
    opaque_before: Option<Res<ViewBinnedRenderPhases<Opaque3dPrepass>>>,
    masked_before: Option<Res<ViewBinnedRenderPhases<AlphaMask3dPrepass>>>,
    shadows: Option<Res<ViewBinnedRenderPhases<Shadow>>>,
    clear: Option<Res<ViewSortedRenderPhases<Transparent3d>>>,
) {
    let clear: usize = clear.map(|c| c.values().map(|p| p.items.len()).sum()).unwrap_or(0);
    let all = binned(opaque) + binned(masked) + binned(opaque_before) + binned(masked_before) + binned(shadows) + clear;
    orders.0.store(all, Ordering::Relaxed);
}

#[allow(clippy::type_complexity)]
fn count_pieces(
    mut game: ResMut<GameRes>,
    orders: Res<Orders>,
    meshes: Res<Assets<Mesh>>,
    pieces: Query<(&Mesh3d, Option<&Joined>)>,
    camera: Single<&VisibleEntities, With<MainCamera>>,
    suns: Query<(&DirectionalLight, &CascadesVisibleEntities)>,
    spots: Query<(&SpotLight, &ViewVisibility, &VisibleMeshEntities)>,
    points: Query<(&PointLight, &ViewVisibility, &CubemapVisibleEntities)>,
) {
    if !game.0.show_frames {
        return;
    }
    let mut load = Load { draw_calls: orders.0.load(Ordering::Relaxed), ..default() };
    let triangles = |e: Entity| match pieces.get(e) {
        Ok((_, Some(joined))) => joined.0,
        Ok((m, None)) => meshes.get(&m.0).map_or(0, |m| m.indices().map_or(m.count_vertices(), |i| i.len()) / 3),
        Err(_) => 0,
    };
    for &e in camera.iter(std::any::TypeId::of::<Mesh3d>()).filter(|&&e| pieces.contains(e)) {
        load.in_view += 1;
        load.triangles += triangles(e);
    }
    let sun = suns.iter().filter(|(l, _)| l.shadow_maps_enabled).flat_map(|(_, c)| c.entities.values().flatten());
    let spot = spots.iter().filter(|(l, v, _)| l.shadow_maps_enabled && v.get()).map(|(_, _, seen)| seen);
    let point = points.iter().filter(|(l, v, _)| l.shadow_maps_enabled && v.get()).flat_map(|(_, _, c)| c.iter());
    for &e in sun.chain(spot).chain(point).flat_map(|seen| &seen.entities) {
        load.in_shadows += 1;
        load.triangles += triangles(e);
    }
    game.0.load = load;
}

/// Measuring: shaders are then ready before they are first used, so that no piece is missing.
#[cfg(not(target_arch = "wasm32"))]
pub fn measuring() -> bool {
    crate::lookup("measure").is_some()
}

/// Frames without a picture: everything is prepared for the graphics card and then thrown away. A machine
/// without one gets through a second of the game in far less time that way.
#[cfg(not(target_arch = "wasm32"))]
pub mod blind {
    use std::sync::atomic::AtomicBool;

    use bevy::render::renderer::{PendingCommandBuffers, RenderGraph, RenderGraphSystems, RenderQueue};

    use super::*;

    /// While set, nothing goes to the graphics card but what was uploaded: a frame then takes what the
    /// processor needs for it, whatever draws the picture.
    #[derive(Resource, Clone, Default)]
    pub struct Blind(Arc<AtomicBool>);

    impl Blind {
        pub fn set(&self, blind: bool) {
            self.0.store(blind, Ordering::Relaxed);
        }

        pub fn is_set(&self) -> bool {
            self.0.load(Ordering::Relaxed)
        }
    }

    pub fn add(app: &mut App) {
        let blind = Blind::default();
        app.insert_resource(blind.clone());
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .insert_resource(blind)
                .add_systems(RenderGraph, drop_the_drawing.after(RenderGraphSystems::Render).before(RenderGraphSystems::Submit));
        }
    }

    fn drop_the_drawing(blind: Res<Blind>, mut pending: ResMut<PendingCommandBuffers>, queue: Res<RenderQueue>) {
        if blind.is_set() {
            pending.finish().for_each(drop);
            queue.submit([]);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod measure {
    use std::collections::BTreeMap;
    use std::time::{Duration, Instant};

    use bevy::diagnostic::DiagnosticsStore;
    use bevy::render::diagnostic::RenderDiagnosticsPlugin;
    use bevy::time::TimeUpdateStrategy;

    use super::blind::Blind;
    use super::*;
    use crate::still::Areas;
    use crate::world::Models;

    #[derive(Resource)]
    struct Measure {
        /// frames drawn, and then frames only prepared, to time each
        drawn: u32,
        prepared: u32,
        settle: u32,
    }

    pub fn add(app: &mut App) {
        let Some(drawn) = crate::lookup("measure").and_then(|n| n.parse().ok()) else { return };
        blind::add(app);
        app.insert_resource(Measure { drawn, prepared: 300, settle: crate::settle(8) })
            .add_plugins(RenderDiagnosticsPlugin)
            .add_systems(Last, run.after(count_pieces));
    }

    #[allow(clippy::too_many_arguments)]
    fn run(
        mut commands: Commands,
        areas: Res<Areas>,
        measure: Res<Measure>,
        blind: Res<Blind>,
        models: Res<Models>,
        server: Res<AssetServer>,
        passes: Res<DiagnosticsStore>,
        mut images: MessageReader<AssetEvent<Image>>,
        mut game: ResMut<GameRes>,
        mut frames: Local<u32>,
        mut since: Local<Option<Instant>>,
        mut drawing: Local<f64>,
        mut times: Local<BTreeMap<String, f64>>,
        mut exit: MessageWriter<AppExit>,
    ) {
        let arrived = images.read().any(|e| matches!(e, AssetEvent::LoadedWithDependencies { .. }));
        if arrived || (*frames == 0 && !models.ready(&server)) {
            *frames = 0;
            return;
        }
        *frames += 1;
        let Some(from) = *since else {
            if *frames >= measure.settle && areas.at_rest() {
                // however long a frame takes here, the world goes on as it does at 60 frames a second
                commands.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_nanos(1_000_000_000 / 60)));
                game.0.frozen = false;
                game.0.show_frames = true;
                *since = Some(Instant::now());
                *frames = 0;
            }
            return;
        };
        let taken = from.elapsed().as_secs_f64() * 1000.0;
        if !blind.is_set() {
            for d in passes.iter() {
                if let Some(name) = d.path().as_str().strip_suffix("/elapsed_gpu") {
                    *times.entry(name.trim_start_matches("render/").into()).or_default() += d.value().unwrap_or(0.0);
                }
            }
            if *frames == measure.drawn {
                *drawing = taken / *frames as f64;
                blind.set(true);
            }
            return;
        }
        // the first ones without a picture still wait for the last ones with it
        if *frames == measure.drawn + 10 {
            *since = Some(Instant::now());
        }
        if *frames < measure.drawn + 10 + measure.prepared {
            return;
        }
        let l = game.0.load;
        println!(
            "measured frame_ms={:.0} processor_ms={:.2} in_view={} in_shadows={} triangles={} draw_calls={}",
            *drawing,
            taken / measure.prepared as f64,
            l.in_view,
            l.in_shadows,
            l.triangles,
            l.draw_calls
        );
        let mut slowest: Vec<_> = times.iter().map(|(k, v)| (*v / measure.drawn as f64, k)).filter(|p| p.0 >= 0.5).collect();
        slowest.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (ms, pass) in slowest {
            println!("  {ms:7.1} ms {pass}");
        }
        exit.write(AppExit::Success);
    }
}
