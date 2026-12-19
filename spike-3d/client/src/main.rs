//! Autonation 3D spike client. Draws what the sim reports and turns input into actions.
//! No game rule or game number lives here: see `spike-sim`.

mod build;
mod demo;
mod hud;
mod look;
mod params;
mod player;
mod touch;
mod world;

use bevy::diagnostic::FrameTimeDiagnosticsPlugin;
use bevy::prelude::*;
use bevy::window::WindowResolution;
use spike_sim::Sim;
use spike_sim::config::TICKS_PER_SECOND;

#[derive(Resource)]
pub struct SimRes(pub Sim);

/// True when the world is frozen for a screenshot.
#[derive(Resource)]
pub struct Frozen(pub bool);

fn main() {
    let params = params::Params::read();
    let mut sim = Sim::scenario(&params.scenario, params.seed)
        .unwrap_or_else(|| Sim::scenario("sample", params.seed).unwrap());
    sim.run(params.warmup_ticks);
    let frozen = params.capture.is_some();

    App::new()
        .add_plugins((
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Autonation 3D spike".into(),
                    canvas: Some("#bevy".into()),
                    fit_canvas_to_parent: true,
                    prevent_default_event_handling: true,
                    resolution: WindowResolution::new(1280, 720),
                    ..default()
                }),
                ..default()
            }),
            FrameTimeDiagnosticsPlugin::default(),
        ))
        .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND as f64))
        .insert_resource(SimRes(sim))
        .insert_resource(Frozen(frozen))
        .insert_resource(params)
        .add_plugins((look::LookPlugin, world::WorldPlugin, player::PlayerPlugin, build::BuildPlugin, hud::HudPlugin, demo::DemoPlugin, touch::TouchPlugin))
        .add_systems(FixedUpdate, step_sim)
        .run();
}

fn step_sim(mut sim: ResMut<SimRes>, frozen: Res<Frozen>) {
    if !frozen.0 {
        sim.0.step();
    }
}
