//! Draws the windows that `autonation_client` describes: the build menu, the machine panel, the Research
//! window, the glossary and the lists of the founder's gear. Their lists are rebuilt when they change; what moves all the time (a machine's
//! progress) only changes in place, and nothing is rebuilt during a click.

use autonation_client::Command;
use autonation_client::build_menu::{BuildCard, BuildColumn, BuildEntry};
use autonation_client::glossary::{self, Entry, Glossary, Group, Page};
use autonation_client::hud::{self as client_hud, Hud, KeyGroup, Row, Section, Tone, Weight};
use autonation_client::icons::{Icon, Sign};
use autonation_client::machine_panel::{Hold, MachinePanel};
use autonation_sim::EntityType;
use bevy::input::touch::Touches;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, Button, observe};

use crate::hud::Scrolls;
use crate::input::UiCommands;
use crate::theme::{self, DIM, EDGE, FAINT, FLAT, Face, LIGHT, Lights, ON_YELLOW, RAISED, RAISED_OVER, RED, Skin, TEAL, WELL, WINDOW, YELLOW, bar, column, row};

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Window {
    Build,
    Machine,
    Research,
    Glossary,
    /// the laptop's or the car's
    List,
}

/// The parts of the windows that are refilled.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// the right end of a window's title strip: how to use it
    Keys(Window),
    Columns,
    Card,
    MachineHead,
    MachineBody,
    MachineButtons,
    Research,
    ListHead,
    List,
    /// everything the glossary has, and the page being read
    Contents,
    Page,
}

#[derive(Component)]
pub struct ProgressRow;
#[derive(Component)]
pub struct ProgressFill;
#[derive(Component)]
pub struct ProgressText;

/// The half of the glossary with the page, which starts at its top.
#[derive(Component)]
pub struct PageBody;

/// An entry of the build menu; pointing at it shows its card.
#[derive(Component)]
pub struct EntryOf(EntityType);

/// The windows as last drawn.
#[derive(Default)]
pub struct Shown {
    open: Option<Window>,
    keys: Vec<KeyGroup>,
    columns: Vec<BuildColumn>,
    card: Option<BuildCard>,
    /// without its progress, which changes in place
    machine: Option<MachinePanel>,
    research: Vec<Section>,
    list: Option<(&'static str, Vec<Section>)>,
    glossary: Option<Glossary>,
}

/// The HUD as last drawn, for the windows here (`update_hud` writes it).
#[derive(Resource, Default)]
pub struct Latest(pub Hud);

// ---------------------------------------------------------------- frames

/// The half of a window that scrolls by itself, while the pointer is on it.
fn pane(node: Node) -> impl Bundle {
    let node = Node { flex_direction: FlexDirection::Column, padding: UiRect::axes(px(16), px(16)), overflow: Overflow::scroll_y(), min_height: px(0), ..node };
    (node, Scrolls, Hovered::default())
}

/// A window in the middle of the screen: a title strip with its keys, then its body.
fn window(commands: &mut Commands, skin: &Skin, which: Window, title: Option<&str>, width: f32, body: impl FnOnce(&mut ChildSpawnerCommands)) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                // clear of the top bar and the hotbar
                padding: UiRect { top: px(66), bottom: px(108), ..default() },
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.025, 0.03, 0.45)),
            Visibility::Hidden,
            which,
        ))
        .with_children(|w| {
            w.spawn((
                Node {
                    width: px(width),
                    max_width: percent(96),
                    max_height: percent(100),
                    border: UiRect { top: px(3), ..UiRect::all(px(1)) },
                    border_radius: BorderRadius::all(px(6)),
                    overflow: Overflow::clip(),
                    ..column(0.0)
                },
                BackgroundColor(WINDOW),
                BorderColor { top: YELLOW, ..BorderColor::all(EDGE) },
            ))
            .with_children(|f| {
                f.spawn((
                    Node {
                        padding: UiRect::axes(px(20), px(9)),
                        justify_content: JustifyContent::SpaceBetween,
                        flex_shrink: 0.0,
                        min_height: px(44),
                        ..row(20.0)
                    },
                    BackgroundColor(WELL),
                ))
                .with_children(|t| {
                    match title {
                        Some(s) => t.spawn(skin.text(s.to_uppercase(), 24.0, Face::Sign, LIGHT)),
                        None => t.spawn((row(0.0), if which == Window::List { Part::ListHead } else { Part::MachineHead })),
                    };
                    t.spawn((Node { flex_shrink: 0.0, ..row(16.0) }, Part::Keys(which)));
                });
                if which == Window::Glossary {
                    // of one height, so nothing moves from page to page
                    f.spawn(Node { height: px(580), min_height: px(0), align_items: AlignItems::Stretch, ..default() }).with_children(|two| {
                        two.spawn((pane(Node { width: px(430), flex_shrink: 0.0, ..default() }), BackgroundColor(WELL)))
                            .with_child((Node { flex_shrink: 0.0, ..column(16.0) }, Part::Contents));
                        two.spawn((pane(Node { flex_grow: 1.0, flex_basis: px(0), ..default() }), PageBody)).with_child((Node { flex_shrink: 0.0, ..column(18.0) }, Part::Page));
                    });
                    return;
                }
                f.spawn((
                    Node { padding: UiRect::axes(px(20), px(16)), overflow: Overflow::scroll_y(), min_height: px(0), ..column(16.0) },
                    Scrolls,
                ))
                .with_children(body);
                // what the building pointed at is, and what one can do with a placed one, are always in sight
                if which == Window::Build {
                    // of one height, so the list above never moves under the pointer
                    f.spawn((
                        Node {
                            height: px(174),
                            padding: UiRect::axes(px(20), px(14)),
                            column_gap: px(20),
                            flex_shrink: 0.0,
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BackgroundColor(WELL),
                        Part::Card,
                    ));
                }
                if which == Window::Machine {
                    f.spawn((
                        Node {
                            padding: UiRect::axes(px(20), px(12)),
                            flex_wrap: FlexWrap::Wrap,
                            flex_shrink: 0.0,
                            column_gap: px(8),
                            row_gap: px(8),
                            ..default()
                        },
                        BackgroundColor(WELL),
                        Part::MachineButtons,
                    ));
                }
            });
        });
}

pub fn spawn_panels(mut commands: Commands, skin: Res<Skin>) {
    let still = |node: Node| Node { flex_shrink: 0.0, ..node };
    window(&mut commands, &skin, Window::Build, Some(client_hud::BUILD_TITLE), 1370.0, |b| {
        b.spawn((still(Node { column_gap: px(12), align_items: AlignItems::Start, ..default() }), Part::Columns));
    });
    window(&mut commands, &skin, Window::Machine, None, 780.0, |b| {
        b.spawn((still(column(16.0)), Part::MachineBody));
        b.spawn((still(column(5.0)), ProgressRow)).with_children(|p| {
            p.spawn((
                Node { height: px(12), border_radius: BorderRadius::all(px(3)), overflow: Overflow::clip(), ..default() },
                BackgroundColor(RAISED_OVER),
            ))
            .with_child((Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(YELLOW), ProgressFill));
            p.spawn((skin.text("", 14.0, Face::Body, DIM), ProgressText));
        });
    });
    window(&mut commands, &skin, Window::Research, Some(client_hud::RESEARCH_TITLE), 1120.0, |b| {
        b.spawn((still(column(20.0)), Part::Research));
    });
    window(&mut commands, &skin, Window::Glossary, Some(glossary::TITLE), 1180.0, |_| {});
    window(&mut commands, &skin, Window::List, None, 1120.0, |b| {
        b.spawn((still(column(20.0)), Part::List));
    });
}

// ---------------------------------------------------------------- what is in them

pub fn send(cmd: Command) -> impl Bundle {
    observe(move |_: On<Activate>, mut ui: ResMut<UiCommands>| ui.0.push(cmd.clone()))
}

fn badge(w: &mut ChildSpawnerCommands, skin: &Skin, text: &str, t: Tone) {
    let color = if t == Tone::Plain { DIM } else { theme::tone(t) };
    w.spawn((
        Node { padding: UiRect::axes(px(7), px(1)), border_radius: BorderRadius::all(px(3)), flex_shrink: 0.0, ..default() },
        BackgroundColor(WELL),
    ))
    .with_child(skin.text(text, 14.0, Face::Sign, color));
}

/// One button, sending its command when clicked. `width` is its share of the row, or its own width.
pub fn spawn_button(w: &mut ChildSpawnerCommands, skin: &Skin, btn: &client_hud::Button, width: Val) {
    let primary = btn.enabled && btn.weight == Weight::Primary;
    let (rest, over, edge) = match (btn.enabled, btn.weight) {
        (false, _) => (FLAT, FLAT, EDGE.with_alpha(0.6)),
        (true, Weight::Primary) => (YELLOW, Color::srgb(1.0, 0.83, 0.38), YELLOW),
        (true, Weight::Danger) => (RAISED, Color::srgb(0.34, 0.14, 0.12), RED.with_alpha(0.55)),
        (true, Weight::Normal) => (RAISED, RAISED_OVER, EDGE),
    };
    let ink = match (btn.enabled, primary) {
        (_, true) => ON_YELLOW,
        (true, _) => LIGHT,
        (false, _) => DIM,
    };
    let mut e = w.spawn((
        Button,
        Hovered::default(),
        Lights { rest, over },
        Node {
            width,
            padding: UiRect::axes(px(12), px(8)),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(4)),
            ..column(3.0)
        },
        BackgroundColor(rest),
        BorderColor::all(edge),
    ));
    if btn.enabled {
        e.insert(send(btn.command.clone()));
    }
    e.with_children(|c| {
        c.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(10.0) }).with_children(|r| {
            r.spawn(row(8.0)).with_children(|l| {
                if let Some(icon) = btn.icon {
                    l.spawn(skin.icon(icon, 17.0, ink));
                }
                l.spawn(skin.text(btn.label.clone(), 16.0, Face::Strong, ink));
            });
            if !btn.badge.is_empty() {
                badge(r, skin, &btn.badge, btn.badge_tone);
            }
            if !btn.key.is_empty() {
                skin.key(r, &btn.key);
            }
        });
        if !btn.detail.is_empty() {
            let color = match (primary, btn.enabled) {
                (true, _) => ON_YELLOW,
                (_, true) => DIM,
                _ => FAINT.mix(&DIM, 0.5),
            };
            c.spawn(skin.text(btn.detail.clone(), 14.0, Face::Body, color));
        }
        if let Some(p) = btn.progress {
            bar(c, p, 6.0, YELLOW);
        }
        for n in &btn.needs {
            theme::need(c, skin, n, ink, primary);
        }
    });
}

fn spawn_entry(w: &mut ChildSpawnerCommands, skin: &Skin, e: &BuildEntry) {
    let (rest, over) = if e.unlocked { (RAISED, RAISED_OVER) } else { (FLAT, FLAT) };
    w.spawn((
        Button,
        Hovered::default(),
        EntryOf(e.ty),
        Lights { rest, over },
        Node {
            padding: UiRect::axes(px(8), px(4)),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(4)),
            min_height: px(58),
            ..row(9.0)
        },
        BackgroundColor(rest),
        BorderColor::all(if e.unlocked { EDGE } else { EDGE.with_alpha(0.5) }),
        send(e.command.clone()),
    ))
    .with_children(|c| {
        c.spawn(Node { justify_content: JustifyContent::Center, flex_shrink: 0.0, ..row(0.0) }).with_children(|i| {
            i.spawn(skin.icon(Icon::Type(e.ty), 46.0, if e.unlocked { LIGHT } else { LIGHT.with_alpha(0.3) }));
            if !e.unlocked {
                let (sign, node) = skin.icon(Icon::Sign(Sign::Locked), 18.0, LIGHT);
                i.spawn((sign, Node { position_type: PositionType::Absolute, ..node }));
            }
        });
        c.spawn(Node { flex_grow: 1.0, flex_shrink: 1.0, flex_basis: px(0), ..column(1.0) }).with_children(|t| {
            t.spawn(skin.text(e.name.clone(), 16.0, Face::Strong, if e.unlocked { LIGHT } else { DIM }));
            if !e.note.is_empty() {
                let color = match (e.unlocked, e.affordable) {
                    (true, false) => RED,
                    (true, true) => DIM,
                    (false, _) => FAINT.mix(&DIM, 0.5),
                };
                t.spawn(skin.text(e.note.clone(), 13.0, Face::Body, color));
            }
        });
        if e.unlocked && !e.key.is_empty() {
            skin.key(c, &e.key);
        }
    });
}

/// A name in the glossary; a click opens its page, if it has one.
fn spawn_name(w: &mut ChildSpawnerCommands, skin: &Skin, e: &Entry, width: Val) {
    let ink = match (e.chosen, e.locked) {
        (true, _) => ON_YELLOW,
        (_, true) => DIM,
        _ => LIGHT,
    };
    let (rest, over) = match (e.chosen, e.to) {
        (true, _) => (YELLOW, YELLOW),
        (_, Some(_)) => (RAISED, RAISED_OVER),
        _ => (FLAT, FLAT),
    };
    let mut b = w.spawn((
        Button,
        Hovered::default(),
        Lights { rest, over },
        Node { width, padding: UiRect::axes(px(8), px(4)), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(4)), min_height: px(40), ..row(8.0) },
        BackgroundColor(rest),
        BorderColor::all(if e.to.is_some() { EDGE } else { EDGE.with_alpha(0.5) }),
    ));
    if let Some(to) = e.to {
        b.insert(send(Command::Read(to)));
    }
    let size = if e.note.is_empty() { 28.0 } else { 40.0 };
    b.with_children(|c| {
        if let Some(icon) = e.icon {
            let tint = if e.chosen && matches!(icon, Icon::Sign(_)) { ON_YELLOW } else { LIGHT.with_alpha(if e.locked { 0.3 } else { 1.0 }) };
            // signs are smaller than pictures: the same room for both, so the names line up
            let drawn = if matches!(icon, Icon::Sign(_)) { size * 0.7 } else { size };
            c.spawn(Node { width: px(size), flex_shrink: 0.0, justify_content: JustifyContent::Center, ..row(0.0) }).with_children(|i| {
                i.spawn(skin.icon(icon, drawn, tint));
                if e.locked {
                    let (sign, node) = skin.icon(Icon::Sign(Sign::Locked), 16.0, LIGHT);
                    i.spawn((sign, Node { position_type: PositionType::Absolute, ..node }));
                }
            });
        }
        c.spawn(Node { flex_grow: 1.0, flex_shrink: 1.0, flex_basis: px(0), ..column(2.0) }).with_children(|t| {
            t.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(8.0) }).with_children(|r| {
                r.spawn(skin.text(e.name.clone(), if e.note.is_empty() { 15.0 } else { 16.0 }, Face::Strong, ink));
                if !e.badge.is_empty() {
                    badge(r, skin, &e.badge, Tone::Plain);
                }
            });
            if !e.note.is_empty() {
                t.spawn(skin.text(e.note.clone(), 14.0, Face::Body, DIM));
            }
        });
    });
}

fn draw_names(w: &mut ChildSpawnerCommands, skin: &Skin, groups: &[Group]) {
    for g in groups {
        w.spawn(column(7.0)).with_children(|c| {
            c.spawn(skin.label(&g.title, YELLOW));
            for two in g.entries.chunks(2) {
                c.spawn(Node { column_gap: px(7), align_items: AlignItems::Stretch, ..default() }).with_children(|r| {
                    two.iter().for_each(|e| spawn_name(r, skin, e, percent(49.2)));
                });
            }
        });
    }
}

fn draw_page(w: &mut ChildSpawnerCommands, skin: &Skin, p: &Page) {
    w.spawn(Node { align_items: AlignItems::Start, ..row(18.0) }).with_children(|r| {
        r.spawn(skin.icon(p.icon, 110.0, LIGHT));
        r.spawn(Node { flex_grow: 1.0, flex_shrink: 1.0, flex_basis: px(0), ..column(8.0) }).with_children(|c| {
            c.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(12.0) }).with_children(|t| {
                t.spawn(skin.text(p.title.clone(), 27.0, Face::Sign, LIGHT));
                for b in p.build.iter().chain(&p.pin) {
                    spawn_button(t, skin, b, Val::Auto);
                }
            });
            c.spawn(skin.text(p.text.clone(), 16.0, Face::Body, LIGHT));
            if !p.facts.is_empty() {
                c.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(28), row_gap: px(6), ..default() }).with_children(|r| {
                    for (what, much) in &p.facts {
                        r.spawn(column(0.0)).with_children(|one| {
                            one.spawn(skin.label(what, FAINT));
                            one.spawn(skin.text(much.clone(), 15.0, Face::Strong, LIGHT));
                        });
                    }
                });
            }
        });
    });
    draw_names(w, skin, &p.groups);
}

/// A titled list of what a building needs or makes.
fn spawn_rows(w: &mut ChildSpawnerCommands, skin: &Skin, title: &str, rows: &[Row]) {
    w.spawn(Node { flex_grow: 1.0, flex_basis: px(0), ..column(7.0) }).with_children(|c| {
        c.spawn(skin.label(title, YELLOW));
        for r in rows {
            c.spawn(Node { align_items: AlignItems::Start, ..row(9.0) }).with_children(|l| {
                // signs are smaller than pictures: the same room for both, so the names line up
                if let Some(icon) = r.icon {
                    let sign = matches!(icon, Icon::Sign(_));
                    l.spawn(Node { width: px(26), height: px(26), flex_shrink: 0.0, justify_content: JustifyContent::Center, ..row(0.0) })
                        .with_child(skin.icon(icon, if sign { 19.0 } else { 26.0 }, TEAL));
                }
                l.spawn(Node { flex_shrink: 1.0, ..column(0.0) }).with_children(|t| {
                    t.spawn(skin.text(r.name.clone(), 15.0, Face::Strong, LIGHT));
                    if !r.detail.is_empty() {
                        let color = if matches!(r.tone, Tone::Warn | Tone::Bad) { theme::tone(r.tone) } else { DIM };
                        t.spawn(skin.text(r.detail.clone(), 13.0, Face::Body, color));
                    }
                });
            });
        }
    });
}

fn draw_card(w: &mut ChildSpawnerCommands, skin: &Skin, card: &BuildCard) {
    let Some(icon) = card.icon else {
        w.spawn(Node { width: percent(100), justify_content: JustifyContent::Center, ..row(0.0) })
            .with_child(skin.text(card.title.clone(), 17.0, Face::Body, DIM));
        return;
    };
    w.spawn(skin.icon(icon, 152.0, LIGHT));
    w.spawn(Node { width: px(330), flex_shrink: 0.0, ..column(6.0) }).with_children(|c| {
        c.spawn(skin.text(card.title.clone(), 25.0, Face::Sign, LIGHT));
        c.spawn(skin.text(card.summary.clone(), 14.0, Face::Body, DIM));
        if !card.locked.is_empty() {
            c.spawn(row(7.0)).with_children(|l| {
                l.spawn(skin.icon(Icon::Sign(Sign::Locked), 15.0, YELLOW));
                l.spawn(skin.text(card.locked.clone(), 14.0, Face::Strong, YELLOW));
            });
        }
        c.spawn(row(20.0)).with_children(|f| {
            for (what, much) in &card.facts {
                f.spawn(column(0.0)).with_children(|one| {
                    one.spawn(skin.label(what, FAINT));
                    one.spawn(skin.text(much.clone(), 15.0, Face::Strong, LIGHT));
                });
            }
        });
    });
    if !card.needs.is_empty() {
        spawn_rows(w, skin, client_hud::NEEDS, &card.needs);
    }
    if !card.makes.is_empty() {
        spawn_rows(w, skin, client_hud::MAKES, &card.makes);
    }
}

fn spawn_hold(w: &mut ChildSpawnerCommands, skin: &Skin, h: &Hold) {
    w.spawn((
        Node { width: px(174), padding: UiRect::all(px(9)), border_radius: BorderRadius::all(px(4)), ..row(9.0) },
        BackgroundColor(WELL),
    ))
    .with_children(|c| {
        c.spawn(skin.icon(h.icon, 36.0, LIGHT));
        c.spawn(Node { flex_grow: 1.0, ..column(3.0) }).with_children(|t| {
            t.spawn(skin.text(h.name.clone(), 13.0, Face::Body, DIM));
            t.spawn(skin.text(h.count.clone(), 15.0, Face::Strong, LIGHT));
            bar(t, h.fill, 4.0, if h.ready { theme::GREEN } else { YELLOW });
        });
    });
}

fn draw_machine(w: &mut ChildSpawnerCommands, skin: &Skin, p: &MachinePanel) {
    w.spawn(Node { align_items: AlignItems::Start, ..row(18.0) }).with_children(|r| {
        r.spawn(skin.icon(p.icon, 84.0, LIGHT));
        r.spawn(Node { flex_shrink: 1.0, flex_grow: 1.0, ..column(8.0) }).with_children(|c| {
            c.spawn(skin.text(p.summary.clone(), 15.0, Face::Body, DIM));
            // how it is doing, in its colour
            c.spawn((
                Node {
                    padding: UiRect::axes(px(12), px(7)),
                    border: UiRect::left(px(4)),
                    border_radius: BorderRadius::all(px(3)),
                    ..default()
                },
                BackgroundColor(WELL),
                BorderColor { left: theme::tone(p.tone), ..BorderColor::all(Color::NONE) },
            ))
            .with_child(skin.text(p.status.clone(), 17.0, Face::Strong, theme::tone(p.tone)));
        });
    });
    w.spawn(Node { column_gap: px(24), align_items: AlignItems::Start, ..default() }).with_children(|r| {
        spawn_rows(r, skin, client_hud::NEEDS, &p.needs);
        r.spawn(Node { flex_grow: 1.0, flex_basis: px(0), ..column(14.0) }).with_children(|c| {
            spawn_rows(c, skin, client_hud::MAKES, &p.makes);
            if p.holds.is_empty() {
                return;
            }
            c.spawn(column(7.0)).with_children(|c| {
                c.spawn(skin.label(client_hud::INSIDE, YELLOW));
                c.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(8), row_gap: px(8), ..default() }).with_children(|r| {
                    for h in &p.holds {
                        spawn_hold(r, skin, h);
                    }
                });
            });
        });
    });
    draw_sections(w, skin, &p.people);
    draw_sections(w, skin, p.choice.as_slice());
    if !p.facts.is_empty() {
        w.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(28), row_gap: px(6), ..default() }).with_children(|r| {
            for (what, much) in &p.facts {
                r.spawn(column(0.0)).with_children(|one| {
                    one.spawn(skin.label(what, FAINT));
                    one.spawn(skin.text(much.clone(), 15.0, Face::Strong, LIGHT));
                });
            }
        });
    }
}

pub fn draw_sections(w: &mut ChildSpawnerCommands, skin: &Skin, sections: &[Section]) {
    for s in sections {
        w.spawn(column(9.0)).with_children(|c| {
            if !s.title.is_empty() {
                c.spawn(skin.label(&s.title, YELLOW));
            }
            // rows of cards of one height
            for cards in s.buttons.chunks(s.columns) {
                c.spawn(Node { column_gap: px(9), align_items: AlignItems::Stretch, ..default() }).with_children(|r| {
                    // the gaps come out of the cards' share
                    let share = percent(100.0 / s.columns as f32 - 0.6);
                    for b in cards {
                        spawn_button(r, skin, b, share);
                    }
                });
            }
        });
    }
}

// ---------------------------------------------------------------- keeping them up to date

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update_panels(
    mut commands: Commands,
    latest: Res<Latest>,
    skin: Res<Skin>,
    mouse: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    mut shown: Local<Shown>,
    mut windows: Query<(&Window, &mut Visibility)>,
    parts: Query<(Entity, &Part)>,
    mut progress: Single<&mut Node, (With<ProgressRow>, Without<ProgressFill>)>,
    mut fill: Single<&mut Node, (With<ProgressFill>, Without<ProgressRow>)>,
    mut words: Single<&mut Text, With<ProgressText>>,
    mut page: Single<&mut ScrollPosition, With<PageBody>>,
) {
    let h = &latest.0;
    let skin = &*skin;
    let windows_open = [
        (h.build_menu.is_some(), Window::Build),
        (h.machine.is_some(), Window::Machine),
        (h.research.is_some(), Window::Research),
        (h.glossary.is_some(), Window::Glossary),
        (h.list.is_some(), Window::List),
    ];
    let open = windows_open.into_iter().find(|(open, _)| *open).map(|(_, w)| w);
    for (w, mut v) in &mut windows {
        let want = if open == Some(*w) { Visibility::Inherited } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
    }
    // A click is a press and a release on one button, so nothing is rebuilt in between.
    let held = mouse.pressed(MouseButton::Left) || touches.iter().next().is_some();
    if held && shown.open == open {
        return;
    }
    shown.open = open;
    let mut fill_part = |part: Part, draw: &mut dyn FnMut(&mut ChildSpawnerCommands)| {
        for (e, p) in &parts {
            if *p == part {
                commands.entity(e).despawn_related::<Children>();
                commands.entity(e).with_children(|w| draw(w));
            }
        }
    };
    if let Some(w) = open
        && shown.keys != h.keys
    {
        fill_part(Part::Keys(w), &mut |c| h.keys.iter().flat_map(|g| &g.hints).for_each(|k| skin.hint(c, k)));
        shown.keys = h.keys.clone();
    }
    if let Some(m) = &h.build_menu {
        if shown.columns != m.columns {
            fill_part(Part::Columns, &mut |c| {
                for col in &m.columns {
                    c.spawn(Node { flex_grow: 1.0, flex_basis: px(0), ..column(6.0) }).with_children(|list| {
                        list.spawn(skin.label(&col.title, YELLOW));
                        for e in &col.entries {
                            spawn_entry(list, skin, e);
                        }
                    });
                }
            });
            shown.columns = m.columns.clone();
        }
        if shown.card.as_ref() != Some(&m.card) {
            fill_part(Part::Card, &mut |c| draw_card(c, skin, &m.card));
            shown.card = Some(m.card.clone());
        }
    }
    if let Some(p) = &h.machine {
        progress.display = if p.progress.is_some() { Display::Flex } else { Display::None };
        if let Some((share, text)) = &p.progress {
            fill.width = percent(share * 100.0);
            if words.0 != *text {
                words.0 = text.clone();
            }
        }
        let still = MachinePanel { progress: None, ..p.clone() };
        let was = shown.machine.as_ref();
        if was != Some(&still) {
            if was.map(|w| &w.title) != Some(&p.title) {
                fill_part(Part::MachineHead, &mut |c| {
                    c.spawn(skin.text(p.title.to_uppercase(), 24.0, Face::Sign, LIGHT));
                });
            }
            if was.map(|w| &w.buttons) != Some(&p.buttons) {
                fill_part(Part::MachineButtons, &mut |c| p.buttons.iter().for_each(|b| spawn_button(c, skin, b, Val::Auto)));
            }
            fill_part(Part::MachineBody, &mut |c| draw_machine(c, skin, p));
            shown.machine = Some(still);
        }
    }
    if let Some(sections) = &h.research
        && shown.research != *sections
    {
        fill_part(Part::Research, &mut |c| draw_sections(c, skin, sections));
        shown.research = sections.clone();
    }
    if let Some(b) = &h.glossary {
        let was = shown.glossary.as_ref();
        if was.map(|w| &w.list) != Some(&b.list) {
            fill_part(Part::Contents, &mut |c| draw_names(c, skin, &b.list));
        }
        if was.map(|w| &w.page) != Some(&b.page) {
            fill_part(Part::Page, &mut |c| draw_page(c, skin, &b.page));
            if was.map(|w| &w.page.title) != Some(&b.page.title) {
                page.0.y = 0.0;
            }
        }
        if was != Some(b) {
            shown.glossary = Some(b.clone());
        }
    }
    if h.list.is_some() && shown.list != h.list {
        let (title, sections) = h.list.as_ref().expect("just checked");
        if shown.list.as_ref().map(|l| l.0) != Some(title) {
            fill_part(Part::ListHead, &mut |c| {
                c.spawn(skin.text(title.to_uppercase(), 24.0, Face::Sign, LIGHT));
            });
        }
        fill_part(Part::List, &mut |c| draw_sections(c, skin, sections));
        shown.list = h.list.clone();
    }
}

/// Pointing at an entry of the build menu shows its card.
pub fn hover_entries(entries: Query<(&EntryOf, &Hovered), Changed<Hovered>>, mut ui: ResMut<UiCommands>) {
    for (e, hovered) in &entries {
        if hovered.get() {
            ui.0.push(Command::Hover(e.0));
        }
    }
}
