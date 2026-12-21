//! Draws `autonation_client::hud::Hud` with Bevy UI: text cards, the hotbar and the Research
//! window's buttons. No wording or numbers are made here.

use autonation_client::hud::{self, Hud, Section, Slot};
use autonation_client::{Command, View};
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, Button, observe};
use bevy::window::{CursorGrabMode, CursorOptions};

use crate::input::UiCommands;
use crate::touch::Pad;
use crate::look::INK;
use crate::{GameRes, ParamsRes};

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_hud).add_systems(Update, (fit_ui, update_hud, scroll_window, capture_ready));
    }
}

const CARD: Color = Color::srgba(0.98, 0.96, 0.90, 0.92);
const PICKED: Color = Color::srgb(0.96, 0.79, 0.30);
const WARN: Color = Color::srgb(0.75, 0.2, 0.15);

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Field {
    Top,
    Target,
    InspectorTitle,
    InspectorBody,
    TutorialTitle,
    TutorialBody,
    Log,
    Help,
    Notice,
}

/// A card that is hidden while its field is empty.
#[derive(Component, Clone, Copy)]
struct CardOf(Field);

#[derive(Component)]
struct Crosshair;
#[derive(Component)]
struct ClickToPlay;
#[derive(Component)]
struct Hotbar;
#[derive(Component)]
struct ResearchWindow;
#[derive(Component)]
struct ResearchBody;

/// What the hotbar and the Research window show now, so they are rebuilt only on change.
#[derive(Default)]
struct Shown {
    hotbar: Vec<Slot>,
    research: Option<Vec<Section>>,
}

fn card() -> (BackgroundColor, BorderColor) {
    (BackgroundColor(CARD), BorderColor::all(INK))
}

fn text(s: impl Into<String>, size: f32) -> (Text, TextFont, TextColor) {
    (Text::new(s), TextFont::from_font_size(size), TextColor(INK))
}

fn boxed(position: Node) -> Node {
    Node {
        position_type: PositionType::Absolute,
        padding: UiRect::axes(px(12), px(8)),
        border: UiRect::all(px(2)),
        flex_direction: FlexDirection::Column,
        row_gap: px(4),
        ..position
    }
}

fn spawn_hud(mut commands: Commands, params: Res<ParamsRes>) {
    let recording = params.0.recording();
    // Top bar.
    commands
        .spawn((boxed(Node { top: px(8), left: px(8), right: px(8), ..default() }), card(), CardOf(Field::Top)))
        .with_child((text("", 16.0), Field::Top));
    // Crosshair and what it points at.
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
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            top: percent(55),
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_child((boxed(Node { position_type: PositionType::Relative, ..default() }), card(), CardOf(Field::Target), children![(text("", 16.0), Field::Target)]));
    if recording {
        return;
    }
    // Inspector, left.
    commands
        .spawn((boxed(Node { top: px(70), left: px(8), width: px(400), ..default() }), card(), CardOf(Field::InspectorTitle)))
        .with_children(|c| {
            c.spawn((text("", 20.0), Field::InspectorTitle));
            c.spawn((text("", 14.0), Field::InspectorBody));
        });
    // Tutorial or tip, right.
    commands
        .spawn((boxed(Node { top: px(70), right: px(8), width: px(380), ..default() }), card(), CardOf(Field::TutorialTitle)))
        .with_children(|c| {
            c.spawn((text("", 14.0), Field::TutorialTitle));
            c.spawn((text("", 15.0), Field::TutorialBody));
        });
    // Event log, bottom-left above the hotbar.
    commands
        .spawn((boxed(Node { bottom: px(86), left: px(8), width: px(520), ..default() }), card(), CardOf(Field::Log)))
        .with_child((text("", 13.0), Field::Log));
    // Controls, bottom-right above the hotbar.
    commands
        .spawn((boxed(Node { bottom: px(86), right: px(8), width: px(470), ..default() }), card(), CardOf(Field::Help)))
        .with_child((text("", 12.0), Field::Help));
    // Notices, centre top.
    commands
        .spawn(Node { position_type: PositionType::Absolute, width: percent(100), top: px(64), justify_content: JustifyContent::Center, ..default() })
        .with_child((boxed(Node { position_type: PositionType::Relative, ..default() }), card(), CardOf(Field::Notice), children![(text("", 18.0), Field::Notice)]));
    // Hotbar.
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            bottom: px(10),
            justify_content: JustifyContent::Center,
            column_gap: px(4),
            flex_wrap: FlexWrap::Wrap,
            row_gap: px(4),
            ..default()
        },
        Hotbar,
    ));
    // "Click to play".
    commands
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100), top: percent(38), justify_content: JustifyContent::Center, ..default() },
            ClickToPlay,
        ))
        .with_child((boxed(Node { position_type: PositionType::Relative, ..default() }), card(), children![text("Click to play: walk the factory floor and build", 22.0)]));
    // The Research window.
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
            BackgroundColor(Color::srgba(0.1, 0.1, 0.12, 0.35)),
            Visibility::Hidden,
            ResearchWindow,
        ))
        .with_child((
            Node {
                width: px(760),
                max_height: percent(88),
                padding: UiRect::all(px(14)),
                border: UiRect::all(px(2)),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                overflow: Overflow::scroll_y(),
                ..default()
            },
            card(),
            ResearchBody,
        ));
}

/// Shrink the HUD on small windows.
fn fit_ui(window: Single<&Window>, mut scale: ResMut<UiScale>) {
    let fit = (window.width() / 1400.0).min(window.height() / 760.0).clamp(0.6, 1.0);
    if (scale.0 - fit).abs() > 0.01 {
        scale.0 = fit;
    }
}

fn field_text(h: &Hud, f: Field) -> String {
    match f {
        Field::Top => h.top.clone(),
        Field::Target => h.target.clone(),
        Field::InspectorTitle => h.inspector.as_ref().map(|i| i.0.clone()).unwrap_or_default(),
        Field::InspectorBody => h.inspector.as_ref().map(|i| i.1.join("\n")).unwrap_or_default(),
        Field::TutorialTitle => h.tutorial.as_ref().map(|t| t.0.clone()).unwrap_or_default(),
        Field::TutorialBody => h.tutorial.as_ref().map(|t| t.1.clone()).unwrap_or_default(),
        Field::Log => h.log.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>().join("\n"),
        Field::Help => h.help.clone(),
        Field::Notice => h.notice.clone().unwrap_or_default(),
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update_hud(
    mut commands: Commands,
    mut game: ResMut<GameRes>,
    params: Res<ParamsRes>,
    cursor: Single<&CursorOptions>,
    mut shown: Local<Shown>,
    mut texts: Query<(&Field, &mut Text, &mut TextColor)>,
    mut cards: Query<(&CardOf, &mut Visibility), (Without<Crosshair>, Without<ClickToPlay>, Without<ResearchWindow>)>,
    mut cross: Query<&mut Visibility, (With<Crosshair>, Without<ClickToPlay>, Without<ResearchWindow>)>,
    mut play: Query<&mut Visibility, (With<ClickToPlay>, Without<Crosshair>, Without<ResearchWindow>)>,
    mut window: Query<&mut Visibility, (With<ResearchWindow>, Without<Crosshair>, Without<ClickToPlay>)>,
    mut nodes: Query<(&CardOf, &mut Node)>,
    hotbar: Query<Entity, With<Hotbar>>,
    body: Query<Entity, With<ResearchBody>>,
) {
    let recording = params.0.recording();
    let h = hud::hud(&mut game.0, recording);
    let g = &game.0;
    for (f, mut t, mut c) in &mut texts {
        let s = field_text(&h, *f);
        if t.0 != s {
            t.0 = s;
        }
        let warn = *f == Field::Log && h.log.last().is_some_and(|l| l.0);
        c.0 = if warn { WARN } else { INK };
    }
    // On a touch screen the tutorial moves to the bottom left, out of the buttons' way.
    for (card, mut node) in &mut nodes {
        if card.0 == Field::TutorialTitle && g.touch && node.top != Val::Auto {
            node.top = Val::Auto;
            node.right = Val::Auto;
            node.left = px(8);
            node.bottom = px(86);
        }
    }
    for (card, mut v) in &mut cards {
        // on a touch screen the buttons stand where the log and the key help would be
        let crowded = g.touch && matches!(card.0, Field::Log | Field::Help);
        let want = if crowded || field_text(&h, card.0).is_empty() { Visibility::Hidden } else { Visibility::Inherited };
        if *v != want {
            *v = want;
        }
    }
    let locked = cursor.grab_mode != CursorGrabMode::None || g.touch;
    for mut v in &mut cross {
        *v = if h.crosshair { Visibility::Inherited } else { Visibility::Hidden };
    }
    for mut v in &mut play {
        *v = if !locked && g.view == View::Walk && g.panel.is_none() && !recording { Visibility::Inherited } else { Visibility::Hidden };
    }
    for mut v in &mut window {
        *v = if h.research.is_some() { Visibility::Inherited } else { Visibility::Hidden };
    }
    if shown.hotbar != h.hotbar {
        for bar in &hotbar {
            commands.entity(bar).despawn_related::<Children>();
            commands.entity(bar).with_children(|b| {
                for s in &h.hotbar {
                    b.spawn((
                        Node {
                            padding: UiRect::axes(px(7), px(4)),
                            border: UiRect::all(px(2)),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            min_width: px(70),
                            ..default()
                        },
                        BackgroundColor(if s.selected { PICKED } else { CARD }),
                        BorderColor::all(INK),
                    ))
                    .with_children(|c| {
                        c.spawn(text(s.key.clone(), 11.0));
                        c.spawn(text(s.name.clone(), 13.0));
                        if !s.price.is_empty() {
                            c.spawn(text(s.price.clone(), 11.0));
                        }
                    });
                }
            });
        }
        shown.hotbar = h.hotbar.clone();
    }
    if shown.research != h.research {
        if let Some(sections) = &h.research {
            for b in &body {
                commands.entity(b).despawn_related::<Children>();
                commands.entity(b).with_children(|w| {
                    w.spawn(text("Research  (Tab or Esc closes)", 22.0));
                    for s in sections {
                        w.spawn(text(s.title.clone(), 17.0));
                        for btn in &s.buttons {
                            let cmd: Command = btn.command.clone();
                            let enabled = btn.enabled;
                            let mut e = w.spawn((
                                Button,
                                Node {
                                    padding: UiRect::axes(px(10), px(5)),
                                    border: UiRect::all(px(2)),
                                    flex_direction: FlexDirection::Column,
                                    ..default()
                                },
                                BackgroundColor(if enabled { Color::WHITE } else { Color::srgba(0.85, 0.83, 0.78, 0.9) }),
                                BorderColor::all(if enabled { INK } else { Color::srgb(0.6, 0.6, 0.6) }),
                            ));
                            if enabled {
                                e.insert(observe(move |_: On<Activate>, mut ui: ResMut<UiCommands>| ui.0.push(cmd.clone())));
                            }
                            e.with_children(|c| {
                                c.spawn(text(btn.label.clone(), 15.0));
                                if !btn.detail.is_empty() {
                                    c.spawn(text(btn.detail.clone(), 12.0));
                                }
                            });
                        }
                    }
                });
            }
        }
        shown.research = h.research.clone();
    }
}

/// The wheel, or a finger dragged on a touch screen, scrolls the Research window.
fn scroll_window(
    scroll: Res<bevy::input::mouse::AccumulatedMouseScroll>,
    pad: Res<Pad>,
    game: Res<GameRes>,
    mut body: Query<&mut ScrollPosition, With<ResearchBody>>,
) {
    let step = if scroll.unit == bevy::input::mouse::MouseScrollUnit::Line { 40.0 } else { 1.0 };
    let by = pad.scroll - scroll.delta.y * step;
    if game.0.panel.is_none() || by == 0.0 {
        return;
    }
    for mut p in &mut body {
        p.0.y = (p.0.y + by).max(0.0);
    }
}

/// In capture mode, tell the screenshot script when the scene has settled.
fn capture_ready(params: Res<ParamsRes>, models: Res<crate::world::Models>, server: Res<AssetServer>, mut frames: Local<u32>) {
    let Some(view) = &params.0.capture else { return };
    // count settled frames only once every model has loaded
    if *frames == 0 && !models.ready(&server) {
        return;
    }
    *frames += 1;
    if *frames == 30 {
        crate::signal_ready(view);
    }
}
