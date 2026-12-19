//! On-screen text: stats, crosshair, what you aim at, the hotbar and the controls.
//! Every number shown comes from the sim's views.

use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, Button, observe};
use bevy::window::CursorOptions;
use spike_sim::config::def;

use crate::SimRes;
use crate::build::{SLOTS, Target, Tool};
use crate::look::INK;
use crate::params::{Params, signal_ready};
use crate::player::{Overhead, ViewMode, frame_factory, is_playing};
use crate::touch::TouchInput;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_hud)
            .add_systems(Update, (fit_ui, update_stats, update_target, update_hotbar, update_overlay, update_help, capture_ready));
    }
}

#[derive(Component)]
struct StatsText;
#[derive(Component)]
struct TargetText;
#[derive(Component)]
pub struct HotbarSlot(pub usize);
/// HUD buttons: a mouse over them or a finger that starts on them doesn't aim at the map.
#[derive(Component, Clone)]
pub struct TouchTarget;
#[derive(Component)]
struct ClickOverlay;
#[derive(Component)]
struct HelpText;
#[derive(Component)]
struct Crosshair;

const CARD: Color = Color::srgba(0.98, 0.96, 0.90, 0.92);

fn card() -> (BackgroundColor, BorderColor, Outline) {
    (BackgroundColor(CARD), BorderColor::all(INK), Outline::default())
}

fn text(s: impl Into<String>, size: f32) -> (Text, TextFont, TextColor) {
    (Text::new(s), TextFont::from_font_size(size), TextColor(INK))
}

fn spawn_hud(mut commands: Commands, params: Res<Params>) {
    let capture = params.recording();
    // Stats, top-left.
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(12),
            left: px(12),
            padding: UiRect::axes(px(12), px(8)),
            border: UiRect::all(px(2)),
            ..default()
        },
        card(),
    ))
    .with_child((text("", 18.0), StatsText));
    // Controls, top-right.
    if !capture {
        commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(12),
                right: px(12),
                padding: UiRect::axes(px(12), px(8)),
                border: UiRect::all(px(2)),
                ..default()
            },
            card(),
        ))
        .with_child((text("", 14.0), HelpText));
    }
    // Crosshair.
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            Crosshair,
        ))
        .with_child(text("+", 30.0));
    // What you aim at, just under the crosshair.
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            top: percent(56),
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_child((text("", 16.0), TargetText));
    // Hotbar.
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            bottom: px(14),
            justify_content: JustifyContent::Center,
            column_gap: px(6),
            // Narrow screens (phones) get two rows instead of buttons off the edge.
            flex_wrap: FlexWrap::Wrap,
            row_gap: px(6),
            ..default()
        })
        .with_children(|bar| {
            for (i, slot) in SLOTS.iter().enumerate() {
                let name = slot.map(|k| def(k).name).unwrap_or("Hand");
                bar.spawn((
                    Button,
                    Hovered::default(),
                    observe(move |_: On<Activate>, mut tool: ResMut<Tool>| tool.slot = i),
                    Node {
                        padding: UiRect::axes(px(10), px(6)),
                        border: UiRect::all(px(2)),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    card(),
                    HotbarSlot(i),
                    TouchTarget,
                ))
                .with_children(|s| {
                    s.spawn(text(format!("{i}"), 12.0));
                    s.spawn(text(name, 15.0));
                });
            }
            // What is otherwise only a key, so a touch screen can do it too.
            let key_button = (
                Button,
                Hovered::default(),
                Node {
                    padding: UiRect::axes(px(10), px(6)),
                    border: UiRect::all(px(2)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    margin: UiRect::left(px(10)),
                    ..default()
                },
                card(),
                TouchTarget,
            );
            bar.spawn((key_button.clone(), observe(|_: On<Activate>, mut tool: ResMut<Tool>, mut sim: ResMut<SimRes>| tool.rotate(&mut sim))))
                .with_children(|s| {
                    s.spawn(text("R", 12.0));
                    s.spawn(text("Rotate", 15.0));
                });
            bar.spawn((
                key_button,
                observe(|_: On<Activate>, sim: Res<SimRes>, mut o: Single<&mut Overhead>| frame_factory(&sim, &mut o)),
            ))
            .with_children(|s| {
                s.spawn(text("F", 12.0));
                s.spawn(text("Frame", 15.0));
            });
        });
    if !capture {
        commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    top: percent(36),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                ClickOverlay,
            ))
            .with_child((
                Node { padding: UiRect::axes(px(18), px(10)), border: UiRect::all(px(2)), ..default() },
                card(),
                children![text("Click to walk the factory floor", 22.0)],
            ));
    }
}

/// Shrink the HUD on small screens (phones) so it doesn't cover the factory.
fn fit_ui(window: Single<&Window>, mut scale: ResMut<UiScale>) {
    let fit = (window.width() / 1280.0).min(window.height() / 640.0).clamp(0.55, 1.0);
    if (scale.0 - fit).abs() > 0.01 {
        scale.0 = fit;
    }
}

fn update_stats(sim: Res<SimRes>, diagnostics: Res<DiagnosticsStore>, params: Res<Params>, mut q: Single<&mut Text, With<StatsText>>) {
    let s = sim.0.stats();
    let mut out = format!(
        "Shipped {}   Bugs in production {}\nRejected by review {}   Minute {}",
        s.shipped,
        s.bugs_in_production,
        s.rejected,
        sim.0.state().tick / (20 * 60) + 1
    );
    if !params.recording()
        && let Some(fps) = diagnostics.get(&FrameTimeDiagnosticsPlugin::FPS).and_then(|d| d.smoothed())
    {
        out.push_str(&format!("\n{fps:.0} fps"));
    }
    q.0 = out;
}

fn update_target(
    params: Res<Params>,
    sim: Res<SimRes>,
    target: Res<Target>,
    tool: Res<Tool>,
    mut q: Single<&mut Text, With<TargetText>>,
) {
    // Screenshots show the factory, not whatever the idle cursor happens to point at.
    if params.recording() {
        return;
    }
    q.0 = match (tool.kind(), target.cell.and_then(|(x, z)| sim.0.inspect_at(x, z))) {
        (None, Some(i)) => {
            let mut s = format!("{}: {}", i.name, i.status);
            for l in &i.lines {
                s.push_str("\n");
                s.push_str(l);
            }
            s
        }
        (Some(k), _) if target.anchor.is_some() && !target.can_place => format!("Can't build the {} here", def(k).name),
        _ => String::new(),
    };
}

fn update_hotbar(tool: Res<Tool>, mut q: Query<(&HotbarSlot, &mut BackgroundColor)>) {
    for (slot, mut bg) in &mut q {
        bg.0 = if slot.0 == tool.slot { Color::srgb(0.96, 0.79, 0.30) } else { CARD };
    }
}

fn update_overlay(
    cursor: Single<&CursorOptions>,
    mode: Res<ViewMode>,
    mut overlay: Query<&mut Visibility, (With<ClickOverlay>, Without<Crosshair>)>,
    mut cross: Single<&mut Visibility, (With<Crosshair>, Without<ClickOverlay>)>,
) {
    for mut v in &mut overlay {
        *v = if is_playing(&cursor) || *mode != ViewMode::Walk { Visibility::Hidden } else { Visibility::Inherited };
    }
    **cross = if *mode == ViewMode::Walk { Visibility::Inherited } else { Visibility::Hidden };
}

/// In capture mode, tell the screenshot script when the scene has settled.
fn capture_ready(params: Res<Params>, mut frames: Local<u32>) {
    let Some(view) = &params.capture else { return };
    *frames += 1;
    if *frames == 90 {
        signal_ready(view);
    }
}

fn update_help(mode: Res<ViewMode>, touch: Res<TouchInput>, mut q: Query<&mut Text, With<HelpText>>) {
    let s = match *mode {
        ViewMode::Overhead if touch.seen => {
            "Hand: drag to pan, tap a building to select it, Rotate turns it\npick a building, then tap to build or drag to lay several\ntwo fingers: pinch zoom, twist rotate  |  long press removes"
        }
        ViewMode::Overhead => {
            "WASD pan  |  Q/E rotate  |  wheel zoom  |  middle drag tilt\n1-6 or click the bar to build  |  0 hand: click selects  |  R rotates\nleft click build (hold to lay several)  |  right click remove\nF frame the factory  |  V walk on the factory floor"
        }
        ViewMode::Walk => {
            "WASD walk  |  Shift run  |  Space jump\n1-6 build  |  0 hand  |  wheel cycles  |  R rotates\nleft click build (hold to lay several)  |  right click remove\nV back to the overhead view  |  Esc free mouse"
        }
    };
    for mut t in &mut q {
        if t.0 != s {
            t.0 = s.into();
        }
    }
}
