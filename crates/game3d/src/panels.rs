//! Draws the build menu and the machine panel that `autonation_client` describes. Their lists are
//! rebuilt when they change; what moves all the time (progress, stock) only updates its text.

use autonation_client::Command;
use autonation_client::build_menu::{BuildColumn, BuildEntry};
use autonation_client::hud::{self as client_hud, Hud};
use autonation_client::machine_panel::{MachinePanel, Tone};
use autonation_sim::EntityType;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, Button, observe};

use crate::hud::{CARD, PICKED, Scrolls, WARN, text};
use crate::input::UiCommands;
use crate::look::INK;

const GOOD: Color = Color::srgb(0.16, 0.5, 0.25);
const SHORT: Color = Color::srgb(0.7, 0.45, 0.05);
const OFF: Color = Color::srgba(0.85, 0.83, 0.78, 0.9);
const OFF_EDGE: Color = Color::srgb(0.6, 0.6, 0.6);

#[derive(Component)]
pub struct BuildWindow;
#[derive(Component)]
pub struct BuildColumns;
#[derive(Component)]
pub struct MachineWindow;
#[derive(Component)]
pub struct MachineButtons;
#[derive(Component)]
pub struct ProgressTrack;
#[derive(Component)]
pub struct ProgressFill;

/// An entry of the build menu; pointing at it shows its card.
#[derive(Component)]
pub struct EntryOf(EntityType);

/// The texts that change in place.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum PanelText {
    CardTitle,
    CardBody,
    MenuHint,
    MachineTitle,
    MachineSummary,
    Status,
    Progress,
    Needs,
    Makes,
    Holds,
    Facts,
}

/// The lists as last drawn.
#[derive(Default)]
pub struct ShownPanels {
    columns: Vec<BuildColumn>,
    buttons: Vec<client_hud::Button>,
}

fn window() -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    }
}

/// The HUD's paper, with nothing showing through.
fn solid_card() -> (BackgroundColor, BorderColor) {
    (BackgroundColor(CARD.with_alpha(1.0)), BorderColor::all(INK))
}

fn body(width: f32) -> Node {
    Node {
        width: px(width),
        max_height: percent(80),
        padding: UiRect::all(px(14)),
        border: UiRect::all(px(2)),
        flex_direction: FlexDirection::Column,
        row_gap: px(8),
        overflow: Overflow::scroll_y(),
        ..default()
    }
}

pub fn spawn_panels(mut commands: Commands) {
    commands.spawn((window(), Visibility::Hidden, BuildWindow)).with_children(|w| {
        w.spawn((body(1120.0), solid_card(), Scrolls)).with_children(|b| {
            b.spawn((Node { column_gap: px(10), align_items: AlignItems::FlexStart, flex_shrink: 0.0, ..default() }, BuildColumns));
            // a fixed height, so the list above never moves under the pointer
            b.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(4), height: px(170), flex_shrink: 0.0, ..default() }).with_children(|c| {
                c.spawn((text("", 19.0), PanelText::CardTitle));
                c.spawn((text("", 14.0), PanelText::CardBody));
            });
            b.spawn((text("", 12.0), PanelText::MenuHint));
        });
    });
    commands.spawn((window(), Visibility::Hidden, MachineWindow)).with_children(|w| {
        w.spawn((body(640.0), solid_card(), Scrolls)).with_children(|b| {
            b.spawn((text("", 23.0), PanelText::MachineTitle));
            b.spawn((text("", 13.0), PanelText::MachineSummary));
            b.spawn((text("", 17.0), PanelText::Status));
            b.spawn((
                Node { height: px(16), flex_shrink: 0.0, border: UiRect::all(px(2)), ..default() },
                BackgroundColor(Color::WHITE),
                BorderColor::all(INK),
                ProgressTrack,
            ))
            .with_child((Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(PICKED), ProgressFill));
            b.spawn((text("", 13.0), PanelText::Progress));
            for t in [PanelText::Needs, PanelText::Makes, PanelText::Holds, PanelText::Facts] {
                b.spawn((text("", 15.0), t));
            }
            b.spawn((Node { flex_wrap: FlexWrap::Wrap, column_gap: px(8), row_gap: px(8), flex_shrink: 0.0, ..default() }, MachineButtons));
        });
    });
}

/// One button of a window, sending its command when clicked.
pub fn spawn_button(w: &mut ChildSpawnerCommands, btn: &client_hud::Button) {
    let mut e = w.spawn((
        Button,
        Node { padding: UiRect::axes(px(10), px(5)), border: UiRect::all(px(2)), flex_direction: FlexDirection::Column, ..default() },
        BackgroundColor(if btn.enabled { Color::WHITE } else { OFF }),
        BorderColor::all(if btn.enabled { INK } else { OFF_EDGE }),
    ));
    if btn.enabled {
        e.insert(send(btn.command.clone()));
    }
    e.with_children(|c| {
        c.spawn(text(btn.label.clone(), 15.0));
        if !btn.detail.is_empty() {
            c.spawn(text(btn.detail.clone(), 12.0));
        }
    });
}

fn send(cmd: Command) -> impl Bundle {
    observe(move |_: On<Activate>, mut ui: ResMut<UiCommands>| ui.0.push(cmd.clone()))
}

fn spawn_entry(w: &mut ChildSpawnerCommands, e: &BuildEntry) {
    w.spawn((
        Button,
        Hovered::default(),
        EntryOf(e.ty),
        Node {
            padding: UiRect::axes(px(8), px(5)),
            border: UiRect::all(px(2)),
            flex_direction: FlexDirection::Column,
            ..default()
        },
        BackgroundColor(if e.unlocked { Color::WHITE } else { OFF }),
        BorderColor::all(if e.unlocked { INK } else { OFF_EDGE }),
        send(e.command.clone()),
    ))
    .with_children(|c| {
        c.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|r| {
            r.spawn(text(e.name.clone(), 15.0));
            if !e.key.is_empty() {
                r.spawn((
                    Node { padding: UiRect::axes(px(5), px(0)), ..default() },
                    BackgroundColor(PICKED),
                    children![text(e.key.clone(), 12.0)],
                ));
            }
        });
        if !e.note.is_empty() {
            let mut note = c.spawn(text(e.note.clone(), 12.0));
            if e.unlocked && !e.affordable {
                note.insert(TextColor(WARN));
            }
        }
    });
}

/// "Title" and its lines, or nothing if there are none.
fn block(title: &str, lines: &[String]) -> String {
    if lines.is_empty() { String::new() } else { format!("{title}\n{}", lines.iter().map(|l| format!("   {l}")).collect::<Vec<_>>().join("\n")) }
}

fn machine_text(p: &MachinePanel, t: PanelText) -> String {
    match t {
        PanelText::MachineTitle => p.title.clone(),
        PanelText::MachineSummary => p.summary.clone(),
        PanelText::Status => p.status.clone(),
        PanelText::Progress => p.progress.as_ref().map(|x| x.1.clone()).unwrap_or_default(),
        PanelText::Needs => block("Needs", &p.needs),
        PanelText::Makes => block("Makes", &p.makes),
        PanelText::Holds => block("Inside", &p.holds),
        PanelText::Facts => p.facts.join("   |   "),
        PanelText::CardTitle | PanelText::CardBody | PanelText::MenuHint => String::new(),
    }
}

fn show(v: &mut Visibility, on: bool) {
    let want = if on { Visibility::Inherited } else { Visibility::Hidden };
    if *v != want {
        *v = want;
    }
}

/// The HUD as of this frame, for the windows here (`update_hud` writes it).
#[derive(Resource, Default)]
pub struct Latest(pub Hud);

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update_panels(
    mut commands: Commands,
    latest: Res<Latest>,
    mut shown: Local<ShownPanels>,
    mut build: Single<&mut Visibility, (With<BuildWindow>, Without<MachineWindow>)>,
    mut machine: Single<&mut Visibility, (With<MachineWindow>, Without<BuildWindow>)>,
    columns: Single<Entity, With<BuildColumns>>,
    buttons: Single<Entity, With<MachineButtons>>,
    mut texts: Query<(&PanelText, &mut Text, &mut TextColor, &mut Node), (Without<ProgressTrack>, Without<ProgressFill>)>,
    mut track: Single<&mut Node, (With<ProgressTrack>, Without<ProgressFill>)>,
    mut fill: Single<&mut Node, (With<ProgressFill>, Without<ProgressTrack>)>,
) {
    let h = &latest.0;
    show(&mut build, h.build_menu.is_some());
    show(&mut machine, h.machine.is_some());
    for (t, mut out, mut color, mut node) in &mut texts {
        let s = match (t, &h.build_menu, &h.machine) {
            (PanelText::CardTitle, Some(m), _) => m.card.0.clone(),
            (PanelText::CardBody, Some(m), _) => m.card.1.join("\n"),
            (PanelText::MenuHint, Some(m), _) => m.hint.clone(),
            (_, _, Some(p)) => machine_text(p, *t),
            _ => continue,
        };
        // an empty line takes no room
        let display = if s.is_empty() { Display::None } else { Display::Flex };
        if node.display != display {
            node.display = display;
        }
        if out.0 != s {
            out.0 = s;
        }
        if let (PanelText::Status, Some(p)) = (t, &h.machine) {
            let want = match p.tone {
                Tone::Good => GOOD,
                Tone::Warn => SHORT,
                Tone::Bad => WARN,
            };
            if color.0 != want {
                color.0 = want;
            }
        }
    }
    if let Some(m) = &h.build_menu
        && shown.columns != m.columns
    {
        commands.entity(*columns).despawn_related::<Children>();
        commands.entity(*columns).with_children(|c| {
            for col in &m.columns {
                c.spawn(Node { width: percent(20), flex_direction: FlexDirection::Column, row_gap: px(6), ..default() }).with_children(|list| {
                    list.spawn(text(col.title.clone(), 17.0));
                    for e in &col.entries {
                        spawn_entry(list, e);
                    }
                });
            }
        });
        shown.columns = m.columns.clone();
    }
    if let Some(p) = &h.machine {
        track.display = if p.progress.is_some() { Display::Flex } else { Display::None };
        fill.width = percent(p.progress.as_ref().map_or(0.0, |x| x.0) * 100.0);
        if shown.buttons != p.buttons {
            commands.entity(*buttons).despawn_related::<Children>();
            commands.entity(*buttons).with_children(|c| {
                for b in &p.buttons {
                    spawn_button(c, b);
                }
            });
            shown.buttons = p.buttons.clone();
        }
    }
}

/// Pointing at an entry of the build menu shows its card.
pub fn hover_entries(mut entries: Query<(&EntryOf, &Hovered, &mut BackgroundColor), Changed<Hovered>>, mut ui: ResMut<UiCommands>) {
    for (e, hovered, mut color) in &mut entries {
        if hovered.get() {
            ui.0.push(Command::Hover(e.0));
        }
        if color.0 == Color::WHITE || color.0 == CARD {
            color.0 = if hovered.get() { CARD } else { Color::WHITE };
        }
    }
}
