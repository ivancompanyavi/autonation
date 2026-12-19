//! `?demo=1`: a scripted 30-second flight over the factory for the demo video.
//!
//! Time moves exactly 1/30 s per rendered frame, and on the web only when the recording
//! script allows the next frame (`window.__demoAllow`), so a slow software renderer still
//! gives a smooth 30 fps video. After each new frame the page title becomes `frame:<n>`.
//! The demo builds through `sim.queue`, like a player would; it adds no rules.

use std::time::Duration;

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use spike_sim::config::CELL_METRES;
use spike_sim::{Action, Dir, Kind};

use crate::SimRes;
use crate::build::{SLOTS, Tool};
use crate::look::INK;
use crate::params::Params;
use crate::player::{Overhead, PlayerSet};

pub const FPS: u32 = 30;

pub struct DemoPlugin;

impl Plugin for DemoPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Clock>()
            .add_systems(Startup, spawn_caption.run_if(is_demo))
            .add_systems(Update, (fly, build, caption).before(PlayerSet).run_if(is_demo))
            .add_systems(Last, gate.run_if(is_demo));
    }
}

fn is_demo(params: Res<Params>) -> bool {
    params.demo
}

#[derive(Resource, Default)]
struct Clock {
    /// Frames whose time has been advanced so far.
    advanced: u32,
    /// The next frame advances time and must be announced.
    announce: bool,
    /// Build steps already queued.
    built: usize,
}

/// Camera keyframes: seconds, focus x and z (cells), yaw, pitch, distance (metres).
const KEYS: [[f32; 6]; 9] = [
    [0.0, 24.0, 24.0, 1.2, 1.0, 80.0],
    [4.0, 24.0, 24.0, 0.5, 0.85, 50.0],
    [8.0, 21.0, 23.0, -0.3, 0.6, 18.0],
    [11.0, 25.0, 23.5, -0.6, 0.62, 18.0],
    [14.0, 30.0, 24.0, -0.9, 0.7, 22.0],
    [17.0, 24.0, 29.0, -0.2, 0.95, 44.0],
    [23.0, 24.0, 30.0, 0.2, 0.9, 40.0],
    [27.0, 24.0, 27.0, 0.6, 0.95, 58.0],
    [30.0, 24.0, 27.0, 0.9, 1.0, 64.0],
];

const CAPTIONS: [(f32, &str); 6] = [
    (0.0, "Autonation 3D: a factory run by unreliable AI agents"),
    (4.0, "Data mines feed coder agents along belts"),
    (8.0, "Coder agents write code blocks. Some of them are buggy."),
    (13.0, "Reviewer agents reject bugs... most of them"),
    (16.5, "Building a second line from above"),
    (23.5, "Manage it from above, or press V to walk the floor"),
];

const BUILD_START: f32 = 16.5;
const BUILD_EVERY: f32 = 0.3;

/// The second line, in the order a player would lay it: same shape as the sample line.
fn build_steps() -> Vec<(Kind, i32, i32, Dir)> {
    let (x0, z) = (14, 30);
    let mut v = vec![(Kind::DataMine, x0, z, Dir::E)];
    v.extend((x0 + 2..x0 + 6).map(|x| (Kind::Belt, x, z, Dir::E)));
    v.push((Kind::Coder, x0 + 6, z, Dir::E));
    v.extend((x0 + 8..x0 + 12).map(|x| (Kind::Belt, x, z, Dir::E)));
    v.push((Kind::Reviewer, x0 + 12, z, Dir::E));
    v.extend((x0 + 14..x0 + 18).map(|x| (Kind::Belt, x, z, Dir::E)));
    v.push((Kind::ShipIt, x0 + 18, z, Dir::E));
    v.push((Kind::Belt, x0 + 13, z + 2, Dir::S));
    v.push((Kind::Belt, x0 + 13, z + 3, Dir::S));
    v.push((Kind::Trash, x0 + 13, z + 4, Dir::S));
    v
}

/// Smooth (Catmull-Rom style) path through the keyframes.
fn sample(t: f32) -> [f32; 5] {
    let t = t.clamp(0.0, KEYS[KEYS.len() - 1][0]);
    let i = KEYS.windows(2).position(|w| t <= w[1][0]).unwrap_or(KEYS.len() - 2);
    let (a, b) = (KEYS[i], KEYS[i + 1]);
    let span = b[0] - a[0];
    let u = (t - a[0]) / span;
    let tangent = |k: usize, j: usize| -> f32 {
        if k == 0 || k == KEYS.len() - 1 {
            return 0.0;
        }
        (KEYS[k + 1][j] - KEYS[k - 1][j]) / (KEYS[k + 1][0] - KEYS[k - 1][0]) * span
    };
    let (h00, h10, h01, h11) = (
        2.0 * u.powi(3) - 3.0 * u * u + 1.0,
        u.powi(3) - 2.0 * u * u + u,
        -2.0 * u.powi(3) + 3.0 * u * u,
        u.powi(3) - u * u,
    );
    let mut out = [0.0; 5];
    for (j, o) in out.iter_mut().enumerate() {
        let j = j + 1;
        *o = h00 * a[j] + h10 * tangent(i, j) + h01 * b[j] + h11 * tangent(i + 1, j);
    }
    out
}

fn fly(time: Res<Time>, mut o: Single<&mut Overhead>) {
    let [fx, fz, yaw, pitch, distance] = sample(time.elapsed_secs());
    o.focus = Vec3::new(fx * CELL_METRES, 0.0, fz * CELL_METRES);
    o.yaw = yaw;
    o.pitch = pitch;
    o.distance = distance;
}

fn build(time: Res<Time>, mut clock: ResMut<Clock>, mut sim: ResMut<SimRes>, mut tool: ResMut<Tool>) {
    let steps = build_steps();
    let t = time.elapsed_secs();
    if t < BUILD_START {
        tool.slot = 0;
    }
    while clock.built < steps.len() && t >= BUILD_START + clock.built as f32 * BUILD_EVERY {
        let (kind, x, z, dir) = steps[clock.built];
        sim.0.queue(Action::Place { kind, x, z, dir });
        if let Some(slot) = SLOTS.iter().position(|s| *s == Some(kind)) {
            tool.slot = slot;
        }
        clock.built += 1;
    }
    if clock.built == steps.len() && t >= BUILD_START + steps.len() as f32 * BUILD_EVERY + 0.5 {
        tool.slot = 0;
    }
}

#[derive(Component)]
struct Caption;

fn spawn_caption(mut commands: Commands) {
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            top: px(96),
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_child((
            Node { padding: UiRect::axes(px(16), px(8)), border: UiRect::all(px(2)), ..default() },
            BackgroundColor(Color::srgba(0.97, 0.95, 0.89, 0.92)),
            BorderColor::all(INK),
            children![(Text::new(""), TextFont::from_font_size(24.0), TextColor(INK), Caption)],
        ));
}

fn caption(time: Res<Time>, mut q: Single<&mut Text, With<Caption>>) {
    let t = time.elapsed_secs();
    let line = CAPTIONS.iter().rev().find(|(s, _)| t >= *s).map(|(_, l)| *l).unwrap_or("");
    if q.0 != line {
        q.0 = line.to_string();
    }
}

/// Decides whether the next frame moves time on, and announces frames that did.
fn gate(mut clock: ResMut<Clock>, mut strategy: ResMut<TimeUpdateStrategy>) {
    if clock.announce {
        signal_frame(clock.advanced);
    }
    let go = clock.advanced < allowed();
    clock.announce = go;
    if go {
        clock.advanced += 1;
    }
    let step = if go { Duration::from_secs_f64(1.0 / FPS as f64) } else { Duration::ZERO };
    *strategy = TimeUpdateStrategy::ManualDuration(step);
}

#[cfg(target_arch = "wasm32")]
fn allowed() -> u32 {
    js_sys::Reflect::get(&js_sys::global(), &js_sys::JsString::from("__demoAllow"))
        .ok()
        .and_then(|v| v.as_f64())
        .map_or(0, |v| v as u32)
}

#[cfg(not(target_arch = "wasm32"))]
fn allowed() -> u32 {
    u32::MAX
}

fn signal_frame(n: u32) {
    #[cfg(target_arch = "wasm32")]
    if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
        doc.set_title(&format!("frame:{n}"));
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = n;
}
