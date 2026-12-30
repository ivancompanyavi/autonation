//! Draws `autonation_client::hud::Hud` with Bevy UI: the top bar, the hotbar, the cards around the view and
//! what the crosshair points at (the windows are in `panels`, the look in `theme`). No wording or numbers
//! are made here. Each part is rebuilt when what it shows changes.

use autonation_client::frames::Screen;
use autonation_client::campus_guide::AreaLabel;
use autonation_client::guidance::{Mark, Objectives};
use autonation_client::hud::{self, Goal, Hud, Inspector, KeyGroup, LogLine, Note, Slot, Stat, Tone, TopBar};
use autonation_client::icons::{Icon, Sign};
use autonation_client::menu::Page;
use autonation_client::{Command, Panel, View};
use bevy::ecs::system::SystemParam;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::render::renderer::RenderAdapterInfo;
use bevy::ui_widgets::{Activate, Button, observe};
use bevy::window::{CursorGrabMode, CursorOptions};

use crate::input::UiCommands;
use crate::look::WEB;
use crate::menus;
use crate::panels;
use crate::talk;
use crate::theme::{self, DIM, EDGE, FAINT, Face, GREEN, LIGHT, ON_YELLOW, PANEL, RAISED, RED, Skin, TEAL, WELL, YELLOW, bar, card, card_node, column, row};
use crate::touch::Pad;
use crate::{GameRes, MainCamera, ParamsRes};

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<panels::Latest>()
            .add_systems(PreStartup, theme::load)
            .add_systems(Startup, (spawn_hud, panels::spawn_panels, talk::spawn_talk, menus::spawn_menus).chain())
            .add_systems(
                Update,
                (
                    fit_ui,
                    time_frames,
                    (update_hud, menus::update_menus, panels::update_panels, talk::update_talk, panels::hover_entries, theme::light_up, place_areas).chain(),
                    scroll_window,
                    capture_ready,
                ),
            );
    }
}

/// The parts of the HUD, each filled with what it shows.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Top,
    Crosshair,
    Target,
    Inspector,
    Objectives,
    Note,
    Log,
    Keys,
    Notice,
    Frames,
    Hotbar,
    ClickToPlay,
    Areas,
}

/// Holds the objectives and the note.
#[derive(Component)]
pub struct GuideColumn;

/// The name of one area on the map, by its place in the list.
#[derive(Component)]
struct AreaName(usize);

/// A window's body, scrolled by the wheel or a dragged finger.
#[derive(Component)]
pub struct Scrolls;

/// Height of the top bar, and where the cards under it and above the hotbar start.
const TOP: f32 = 56.0;
const BELOW_TOP: f32 = TOP + 14.0;
const ABOVE_HOTBAR: f32 = 112.0;
const MARGIN: f32 = 14.0;
/// What an open window neither hides nor dims.
const OVER_WINDOWS: GlobalZIndex = GlobalZIndex(1);
/// Nor does a menu hide these.
const OVER_MENUS: GlobalZIndex = GlobalZIndex(3);

fn spawn_hud(mut commands: Commands, params: Res<ParamsRes>) {
    let place = |node: Node| Node { position_type: PositionType::Absolute, ..node };
    // Across the whole width, with its content in the middle.
    let centred = |node: Node| Node { width: percent(100), justify_content: JustifyContent::Center, ..place(node) };
    commands.spawn((place(Node { top: px(0), left: px(0), right: px(0), ..default() }), Part::Top, OVER_WINDOWS));
    commands.spawn((centred(Node { height: percent(100), align_items: AlignItems::Center, ..default() }), Part::Crosshair)).with_child((
        Node { width: px(7), height: px(7), border: UiRect::all(px(1)), border_radius: BorderRadius::MAX, ..default() },
        BackgroundColor(Color::WHITE),
        BorderColor::all(Color::srgba(0.0, 0.0, 0.0, 0.7)),
    ));
    if params.0.recording() {
        return;
    }
    commands.spawn((place(Node { width: percent(100), height: percent(100), ..default() }), Part::Areas));
    commands.spawn((centred(Node { top: percent(56), ..default() }), Part::Target));
    commands.spawn((place(Node { top: px(BELOW_TOP), left: px(MARGIN), width: px(330), ..default() }), Part::Inspector));
    // The right side: what there is to do, under it what there is to know, and at the bottom the keys. When the
    // cards leave no room for the keys, those wrap to the left of them instead of being covered.
    let side = Node {
        top: px(BELOW_TOP),
        bottom: px(ABOVE_HOTBAR),
        left: px(0),
        right: px(MARGIN),
        flex_wrap: FlexWrap::WrapReverse,
        align_items: AlignItems::FlexStart,
        align_content: AlignContent::FlexStart,
        column_gap: px(10),
        ..column(10.0)
    };
    commands.spawn((place(side), Pickable::IGNORE)).with_children(|s| {
        s.spawn((Node { width: px(350), flex_shrink: 0.0, ..column(10.0) }, GuideColumn)).with_children(|c| {
            c.spawn((Node::default(), Part::Objectives));
            c.spawn((Node::default(), Part::Note));
        });
        s.spawn((Node { margin: UiRect::top(auto()), flex_shrink: 0.0, ..default() }, Part::Keys));
    });
    commands.spawn((place(Node { bottom: px(ABOVE_HOTBAR), left: px(MARGIN), width: px(430), ..column(4.0) }), Part::Log));
    commands.spawn((centred(Node { top: px(BELOW_TOP), ..default() }), Part::Notice, OVER_MENUS));
    commands.spawn((centred(Node { bottom: px(ABOVE_HOTBAR), ..default() }), Part::Frames, OVER_MENUS));
    commands.spawn((
        centred(Node { bottom: px(MARGIN), column_gap: px(5), row_gap: px(5), flex_wrap: FlexWrap::Wrap, ..default() }),
        Part::Hotbar,
        OVER_WINDOWS,
    ));
    commands.spawn((centred(Node { top: percent(36), ..default() }), Part::ClickToPlay));
}

fn fit_ui(window: Single<&Window>, game: Res<GameRes>, mut scale: ResMut<UiScale>) {
    let fit = hud::ui_scale(window.width(), window.height(), game.0.touch);
    if (scale.0 - fit).abs() > 0.01 {
        scale.0 = fit;
    }
}

/// Times every frame, and notes for the readout what draws them.
fn time_frames(time: Res<Time<Real>>, gpu: Option<Res<RenderAdapterInfo>>, window: Single<&Window>, mut game: ResMut<GameRes>) {
    let g = &mut game.0;
    g.frames.tick(time.delta_secs());
    let (width, height) = (window.physical_width(), window.physical_height());
    if g.show_frames && (g.screen.width != width || g.screen.height != height) {
        g.screen = Screen { width, height, gpu: gpu.map(|i| i.name.clone()).unwrap_or_default(), unlimited: !WEB };
    }
}

// ---------------------------------------------------------------- the parts

fn draw_top(w: &mut ChildSpawnerCommands, skin: &Skin, t: &TopBar) {
    w.spawn((
        Node {
            width: percent(100),
            min_height: px(TOP),
            border: UiRect::bottom(px(2)),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Stretch,
            // a phone held upright has no room for all of it on one line
            flex_wrap: FlexWrap::Wrap,
            ..default()
        },
        BackgroundColor(PANEL),
        BorderColor::all(EDGE),
    ))
    .with_children(|b| {
        b.spawn(row(18.0)).with_children(|l| {
            // the round, on a yellow plate
            l.spawn((
                Node { height: percent(100), padding: UiRect::axes(px(20), px(0)), align_items: AlignItems::Center, ..default() },
                BackgroundColor(YELLOW),
            ))
            .with_child(skin.text(t.round.to_uppercase(), 24.0, Face::Sign, ON_YELLOW));
            l.spawn(row(8.0)).with_children(|c| {
                c.spawn(skin.icon(Icon::Sign(Sign::Clock), 18.0, DIM));
                c.spawn(skin.text(t.clock.clone(), 18.0, Face::Strong, LIGHT));
                c.spawn((
                    Node { padding: UiRect::axes(px(7), px(1)), border_radius: BorderRadius::all(px(3)), ..default() },
                    BackgroundColor(if t.paused { YELLOW } else { RAISED }),
                ))
                .with_child(skin.text(t.speed.clone(), 14.0, Face::Sign, if t.paused { ON_YELLOW } else { LIGHT }));
            });
        });
        // with nothing left to pitch for, the numbers have the right end of the bar for themselves
        let end = if t.goal.is_some() { 0.0 } else { MARGIN };
        b.spawn(Node { flex_shrink: 0.0, padding: UiRect::right(px(end)), ..row(26.0) }).with_children(|m| {
            for s in &t.stats {
                draw_stat(m, skin, s);
            }
        });
        if let Some(g) = &t.goal {
            b.spawn(Node { padding: UiRect::axes(px(16), px(0)), width: px(330), ..row(12.0) }).with_children(|r| draw_goal(r, skin, g));
        }
    });
}

fn draw_stat(w: &mut ChildSpawnerCommands, skin: &Skin, s: &Stat) {
    w.spawn(row(9.0)).with_children(|r| {
        r.spawn(skin.icon(Icon::Sign(s.icon), 22.0, YELLOW));
        r.spawn(column(0.0)).with_children(|c| {
            c.spawn(skin.label(s.label, DIM));
            c.spawn(Node { align_items: AlignItems::Baseline, ..row(6.0) }).with_children(|v| {
                v.spawn(skin.text(s.value.clone(), 18.0, Face::Strong, LIGHT));
                if !s.note.is_empty() {
                    v.spawn(skin.text(s.note.clone(), 13.0, Face::Body, DIM));
                }
            });
        });
    });
}

fn draw_goal(w: &mut ChildSpawnerCommands, skin: &Skin, g: &Goal) {
    w.spawn(skin.icon(Icon::Sign(Sign::Pitch), 22.0, YELLOW));
    w.spawn(Node { flex_grow: 1.0, ..column(3.0) }).with_children(|c| {
        c.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(10.0) }).with_children(|r| {
            r.spawn(skin.label(&g.label, DIM));
            r.spawn(skin.text(g.price.clone(), 14.0, Face::Strong, LIGHT));
        });
        if let Some(saved) = g.saved {
            bar(c, saved, 5.0, YELLOW);
        }
        if let Some(p) = &g.product {
            // one line: its picture says which product
            c.spawn(row(7.0)).with_children(|r| {
                r.spawn(skin.icon(p.icon, 16.0, LIGHT));
                r.spawn(Node { flex_grow: 1.0, ..column(0.0) }).with_children(|b| bar(b, p.share, 5.0, theme::need_color(p)));
                r.spawn(skin.text(p.amount.clone(), 14.0, Face::Strong, LIGHT));
            });
        }
    });
}

fn draw_target(w: &mut ChildSpawnerCommands, skin: &Skin, text: &str, t: Tone) {
    w.spawn((card_node(Node { max_width: px(620), ..default() }), card(theme::tone(t)))).with_child(skin.text(text, 16.0, Face::Strong, LIGHT));
}

fn draw_inspector(w: &mut ChildSpawnerCommands, skin: &Skin, i: &Inspector) {
    w.spawn((card_node(Node { width: percent(100), row_gap: px(5), ..default() }), card(theme::tone(i.tone)))).with_children(|c| {
        c.spawn(row(12.0)).with_children(|r| {
            r.spawn(skin.icon(i.icon, 58.0, LIGHT));
            r.spawn(Node { flex_shrink: 1.0, ..column(2.0) }).with_children(|t| {
                t.spawn(skin.text(i.title.clone(), 22.0, Face::Sign, LIGHT));
                if !i.status.is_empty() {
                    t.spawn(skin.text(i.status.clone(), 14.0, Face::Strong, theme::tone(i.tone)));
                }
            });
        });
        if !i.summary.is_empty() {
            c.spawn(skin.text(i.summary.clone(), 14.0, Face::Body, LIGHT));
        }
        for (what, much) in &i.facts {
            skin.fact(c, what, much);
        }
    });
}

/// By touch, a tap on the card asks Aurora.
fn draw_objectives(w: &mut ChildSpawnerCommands, skin: &Skin, o: &Objectives, touch: bool) {
    let mut goal = w.spawn((card_node(Node { width: percent(100), row_gap: px(7), ..default() }), card(YELLOW)));
    if touch {
        goal.insert((Button, observe(|_: On<Activate>, mut ui: ResMut<UiCommands>| ui.0.push(Command::AskAurora))));
    }
    goal.with_children(|c| {
        c.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(10.0) }).with_children(|r| {
            r.spawn(skin.label(&o.round, YELLOW));
            r.spawn(skin.text(format!("{} / {}", o.done, o.total), 14.0, Face::Sign, DIM));
        });
        for l in &o.lines {
            let now = l.mark == Mark::Now;
            let (fill, edge, ink) = match l.mark {
                Mark::Done => (GREEN, GREEN, FAINT),
                Mark::Now => (Color::NONE, YELLOW, LIGHT),
                Mark::Later => (Color::NONE, FAINT, DIM),
            };
            c.spawn(Node { align_items: AlignItems::Start, ..row(10.0) }).with_children(|r| {
                r.spawn((
                    Node {
                        width: px(12),
                        height: px(12),
                        margin: UiRect::top(px(if now { 4 } else { 2 })),
                        border: UiRect::all(px(2)),
                        border_radius: BorderRadius::all(px(2)),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    BackgroundColor(fill),
                    BorderColor::all(edge),
                ));
                r.spawn(Node { flex_grow: 1.0, flex_shrink: 1.0, ..column(5.0) }).with_children(|t| {
                    t.spawn(skin.text(l.text.clone(), if now { 17.0 } else { 14.0 }, if now { Face::Strong } else { Face::Body }, ink));
                    if !now {
                        return;
                    }
                    if !o.how.is_empty() {
                        t.spawn(skin.text(o.how.clone(), 14.0, Face::Body, DIM));
                    }
                    if let Some((amount, share)) = &o.progress {
                        t.spawn(row(9.0)).with_children(|p| {
                            p.spawn(Node { flex_grow: 1.0, ..column(0.0) }).with_children(|b| bar(b, *share, 6.0, YELLOW));
                            p.spawn(skin.text(amount.clone(), 14.0, Face::Strong, LIGHT));
                        });
                    }
                    for k in &o.keys {
                        skin.hint(t, k);
                    }
                });
            });
        }
        for (what, much) in &o.facts {
            skin.fact(c, what, much);
        }
    });
}

/// By touch, a tap on the card puts it away.
fn draw_note(w: &mut ChildSpawnerCommands, skin: &Skin, n: &Note, touch: bool) {
    let accent = if n.text.is_empty() { TEAL } else { YELLOW };
    let mut note = w.spawn((card_node(Node { width: percent(100), row_gap: px(8), ..default() }), card(accent)));
    if touch {
        note.insert((Button, observe(|_: On<Activate>, mut ui: ResMut<UiCommands>| ui.0.push(Command::GotIt))));
    }
    note.with_children(|c| {
        c.spawn(row(10.0)).with_children(|r| {
            if let Some(icon) = n.icon {
                r.spawn(skin.icon(icon, if matches!(icon, Icon::Sign(_)) { 24.0 } else { 44.0 }, YELLOW));
            }
            r.spawn(Node { flex_shrink: 1.0, ..default() }).with_child(skin.label(&n.title, accent));
        });
        if !n.text.is_empty() {
            c.spawn(skin.text(n.text.clone(), 15.0, Face::Body, LIGHT));
        }
        if !n.says.is_empty() {
            c.spawn((
                Node { padding: UiRect::all(px(10)), border_radius: BorderRadius::all(px(4)), ..column(5.0) },
                BackgroundColor(WELL),
            ))
            .with_children(|s| {
                s.spawn(row(7.0)).with_children(|r| {
                    r.spawn(skin.icon(Icon::Sign(Sign::Speech), 16.0, TEAL));
                    r.spawn(skin.text(n.speaker.clone(), 15.0, Face::Sign, TEAL));
                });
                s.spawn(skin.text(n.says.clone(), 14.0, Face::Body, DIM));
            });
        }
        if !n.keys.is_empty() {
            c.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: px(5), ..row(16.0) }).with_children(|k| n.keys.iter().for_each(|h| skin.hint(k, h)));
        }
    });
}

fn draw_frames(w: &mut ChildSpawnerCommands, skin: &Skin, (rate, rest): &(String, String)) {
    w.spawn((card_node(Node { align_items: AlignItems::Center, ..row(14.0) }), BackgroundColor(PANEL))).with_children(|c| {
        c.spawn((skin.text(rate.clone(), 24.0, Face::Sign, YELLOW), TextLayout::no_wrap()));
        c.spawn(skin.text(rest.clone(), 13.0, Face::Body, LIGHT));
    });
}

fn draw_log(w: &mut ChildSpawnerCommands, skin: &Skin, lines: &[LogLine]) {
    for l in lines {
        let accent = if l.speaker.is_empty() { theme::tone(l.tone) } else { TEAL };
        w.spawn((
            Node {
                padding: UiRect::axes(px(10), px(5)),
                border: UiRect::left(px(3)),
                border_radius: BorderRadius::all(px(3)),
                align_items: AlignItems::Start,
                align_self: AlignSelf::Start,
                ..row(10.0)
            },
            BackgroundColor(PANEL.with_alpha(0.78)),
            BorderColor { left: accent, ..BorderColor::all(Color::NONE) },
        ))
        .with_children(|r| {
            r.spawn((skin.text(l.time.clone(), 14.0, Face::Sign, DIM), Node { flex_shrink: 0.0, ..default() }));
            r.spawn(column(0.0)).with_children(|c| {
                if !l.speaker.is_empty() {
                    c.spawn(skin.text(l.speaker.clone(), 13.0, Face::Sign, TEAL));
                }
                c.spawn(skin.text(l.text.clone(), 14.0, Face::Body, LIGHT));
            });
        });
    }
}

fn draw_keys(w: &mut ChildSpawnerCommands, skin: &Skin, groups: &[KeyGroup]) {
    w.spawn((card_node(Node { column_gap: px(28), ..default() }), BackgroundColor(PANEL))).with_children(|c| {
        c.spawn(Node { column_gap: px(28), align_items: AlignItems::Start, ..default() }).with_children(|r| {
            for g in groups {
                r.spawn(column(5.0)).with_children(|k| {
                    if !g.title.is_empty() {
                        k.spawn(skin.label(g.title, YELLOW));
                    }
                    for h in &g.hints {
                        skin.hint(k, h);
                    }
                });
            }
        });
    });
}

fn draw_slot(w: &mut ChildSpawnerCommands, skin: &Skin, s: &Slot) {
    let empty = s.icon.is_none();
    let (fill, edge) = match (s.selected, empty) {
        (true, _) => (RAISED, YELLOW),
        (false, true) => (PANEL.with_alpha(0.45), EDGE.with_alpha(0.5)),
        (false, false) => (PANEL, EDGE),
    };
    w.spawn((
        Node {
            width: px(82),
            height: px(84),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(5)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::End,
            padding: UiRect::bottom(px(3)),
            ..default()
        },
        BackgroundColor(fill),
        BorderColor::all(edge),
    ))
    .with_children(|c| {
        if let Some(icon) = s.icon {
            let sign = matches!(icon, Icon::Sign(_));
            let tint = if s.affordable { LIGHT } else { LIGHT.with_alpha(0.4) };
            c.spawn(Node { margin: UiRect::bottom(px(if sign { 9 } else { 0 })), ..default() }).with_child(skin.icon(icon, if sign { 30.0 } else { 46.0 }, tint));
        }
        // a long name in smaller letters: they all fit in one line
        let size = 13.0 * (15.0 / s.name.chars().count() as f32).min(1.0);
        c.spawn((skin.text(s.name.clone(), size, Face::Sign, if s.selected { YELLOW } else { LIGHT }), TextLayout::no_wrap()));
        if !s.price.is_empty() {
            c.spawn(skin.text(s.price.clone(), 13.0, Face::Sign, if s.affordable { DIM } else { RED }));
        }
        if !s.key.is_empty() {
            c.spawn(Node { position_type: PositionType::Absolute, top: px(2), left: px(6), ..default() })
                .with_child(skin.text(s.key.clone(), 14.0, Face::Sign, if empty { FAINT } else { DIM }));
        }
    });
}

/// Centred on a point that `place_areas` moves to where the area is on screen.
fn draw_area(w: &mut ChildSpawnerCommands, skin: &Skin, i: usize, a: &AreaLabel) {
    let point = Node { position_type: PositionType::Absolute, width: px(0), justify_content: JustifyContent::Center, ..default() };
    w.spawn((point, Visibility::Hidden, AreaName(i))).with_children(|p| {
        p.spawn((card_node(Node { flex_shrink: 0.0, align_items: AlignItems::Center, ..column(1.0) }), card(theme::tone(a.tone)))).with_children(|c| {
            c.spawn(skin.text(a.name.clone(), 20.0, Face::Sign, LIGHT));
            if !a.detail.is_empty() {
                c.spawn(skin.text(a.detail.clone(), 14.0, Face::Strong, theme::tone(a.tone)));
            }
        });
    });
}

/// The names stay over their areas as the map moves.
fn place_areas(
    latest: Res<panels::Latest>,
    camera: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    scale: Res<UiScale>,
    mut names: Query<(&AreaName, &mut Node, &mut Visibility)>,
) {
    let (camera, eye) = *camera;
    for (n, mut node, mut v) in &mut names {
        let spot = latest.0.areas.get(n.0).and_then(|a| camera.world_to_viewport(eye, a.at).ok());
        *v = if spot.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        if let Some(p) = spot {
            (node.left, node.top) = (px(p.x / scale.0), px(p.y / scale.0));
        }
    }
}

fn draw_notice(w: &mut ChildSpawnerCommands, skin: &Skin, text: &str) {
    w.spawn((card_node(Node { max_width: px(560), ..default() }), card(YELLOW))).with_child(skin.text(text, 17.0, Face::Strong, LIGHT));
}

fn draw_click_to_play(w: &mut ChildSpawnerCommands, skin: &Skin) {
    let (title, text) = hud::CLICK_TO_PLAY;
    w.spawn((card_node(Node { align_items: AlignItems::Center, padding: UiRect::axes(px(34), px(16)), row_gap: px(2), ..default() }), card(YELLOW)))
        .with_children(|c| {
            c.spawn(skin.text(title.to_uppercase(), 32.0, Face::Sign, YELLOW));
            c.spawn(skin.text(text, 17.0, Face::Body, LIGHT));
        });
}

// ---------------------------------------------------------------- keeping them up to date

/// The parts on screen, to refill or hide.
#[derive(SystemParam)]
pub struct Parts<'w, 's> {
    commands: Commands<'w, 's>,
    all: Query<'w, 's, (Entity, &'static Part, &'static mut Visibility, &'static mut Node)>,
}

impl Parts<'_, '_> {
    fn show(&mut self, part: Part, on: bool) {
        let want = if on { Visibility::Inherited } else { Visibility::Hidden };
        for (_, p, mut v, _) in &mut self.all {
            if *p == part && *v != want {
                *v = want;
            }
        }
    }

    fn fill(&mut self, part: Part, draw: impl FnOnce(&mut ChildSpawnerCommands)) {
        let found = self.all.iter().find(|(_, p, _, _)| **p == part).map(|(e, ..)| e);
        if let Some(e) = found {
            self.commands.entity(e).despawn_related::<Children>();
            self.commands.entity(e).with_children(draw);
        }
    }
}

pub fn update_hud(
    mut parts: Parts,
    skin: Res<Skin>,
    mut game: ResMut<GameRes>,
    params: Res<ParamsRes>,
    cursor: Single<&CursorOptions>,
    mut latest: ResMut<panels::Latest>,
    mut drawn: Local<bool>,
    guide: Option<Single<&mut Node, (With<GuideColumn>, Without<Part>)>>,
) {
    let skin = &*skin;
    let h = hud::hud(&mut game.0, params.0.recording());
    let g = &game.0;
    // the first frame draws everything
    let first = !std::mem::replace(&mut *drawn, true);
    let was: &Hud = &latest.0;

    if first || was.top != h.top {
        parts.fill(Part::Top, |w| draw_top(w, skin, &h.top));
    }
    if first || was.hotbar != h.hotbar {
        parts.fill(Part::Hotbar, |w| h.hotbar.iter().for_each(|s| draw_slot(w, skin, s)));
    }
    if (&was.target, was.target_tone) != (&h.target, h.target_tone) {
        parts.fill(Part::Target, |w| draw_target(w, skin, &h.target, h.target_tone));
    }
    if let Some(i) = h.inspector.as_ref().filter(|_| was.inspector != h.inspector) {
        parts.fill(Part::Inspector, |w| draw_inspector(w, skin, i));
    }
    if let Some(o) = h.objectives.as_ref().filter(|_| was.objectives != h.objectives) {
        parts.fill(Part::Objectives, |w| draw_objectives(w, skin, o, g.touch));
    }
    if let Some(n) = h.note.as_ref().filter(|_| was.note != h.note) {
        parts.fill(Part::Note, |w| draw_note(w, skin, n, g.touch));
    }
    if was.log != h.log {
        parts.fill(Part::Log, |w| draw_log(w, skin, &h.log));
    }
    if was.keys != h.keys {
        parts.fill(Part::Keys, |w| draw_keys(w, skin, &h.keys));
    }
    if let Some(f) = h.frames.as_ref().filter(|_| was.frames != h.frames) {
        parts.fill(Part::Frames, |w| draw_frames(w, skin, f));
    }
    if let Some(n) = h.notice.as_ref().filter(|_| was.notice != h.notice) {
        parts.fill(Part::Notice, |w| draw_notice(w, skin, n));
    }
    let words = |l: &[AreaLabel]| l.iter().map(|a| (a.name.clone(), a.detail.clone())).collect::<Vec<_>>();
    if words(&was.areas) != words(&h.areas) {
        parts.fill(Part::Areas, |w| h.areas.iter().enumerate().for_each(|(i, a)| draw_area(w, skin, i, a)));
    }
    if first {
        parts.fill(Part::ClickToPlay, |w| draw_click_to_play(w, skin));
    }

    let window = g.covered();
    // nothing of it shows over the opening either
    let menu = h.menu.is_some() || h.cinema.is_some();
    parts.show(Part::Top, !menu);
    // the number keys pick replies then
    parts.show(Part::Hotbar, !menu && h.conversation.is_none());
    let locked = cursor.grab_mode != CursorGrabMode::None || g.touch;
    parts.show(Part::Crosshair, h.crosshair);
    parts.show(Part::Target, !h.target.is_empty());
    parts.show(Part::Inspector, h.inspector.is_some());
    parts.show(Part::Objectives, h.objectives.is_some() && !window);
    parts.show(Part::Note, h.note.is_some() && !window);
    // on a touch screen the buttons stand where the log would be
    parts.show(Part::Log, !g.touch && !window && !h.log.is_empty());
    // a window shows its keys itself
    parts.show(Part::Keys, !window && !h.keys.is_empty());
    parts.show(Part::Areas, !window && !h.areas.is_empty());
    parts.show(Part::Notice, h.notice.is_some());
    parts.show(Part::Frames, h.frames.is_some());
    parts.show(Part::ClickToPlay, !locked && g.view == View::Walk && !window && params.0.capture.is_none());
    // a card that isn't there leaves its place to the other
    for (_, p, _, mut node) in &mut parts.all {
        let there = match p {
            Part::Objectives => h.objectives.is_some(),
            Part::Note => h.note.is_some(),
            _ => continue,
        };
        let display = if there { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
    // On a touch screen they stand at the bottom left, out of the buttons' way.
    if let Some(mut guide) = guide.filter(|n| g.touch && n.position_type != PositionType::Absolute) {
        guide.position_type = PositionType::Absolute;
        (guide.left, guide.bottom) = (px(MARGIN), px(0));
    }
    latest.0 = h;
}

/// The wheel, or a finger dragged on a touch screen, scrolls the open window.
fn scroll_window(
    scroll: Res<bevy::input::mouse::AccumulatedMouseScroll>,
    pad: Res<Pad>,
    game: Res<GameRes>,
    mut last: Local<(Option<Panel>, Option<Page>)>,
    mut body: Query<(&mut ScrollPosition, Option<&Hovered>), With<Scrolls>>,
) {
    // every window opens at its top
    let open = (game.0.panel, game.0.menu.as_ref().map(|m| m.page().clone()));
    if *last != open {
        *last = open;
        for (mut p, _) in &mut body {
            p.0.y = 0.0;
        }
    }
    let step = if scroll.unit == bevy::input::mouse::MouseScrollUnit::Line { 40.0 } else { 1.0 };
    let by = pad.scroll - scroll.delta.y * step;
    if !game.0.covered() || by == 0.0 {
        return;
    }
    // of a window in two halves, only the one under the pointer
    let on_one = body.iter().any(|(_, over)| over.is_some_and(|h| h.get()));
    for (mut p, over) in &mut body {
        if on_one && !over.is_some_and(|h| h.get()) {
            continue;
        }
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
    // (software rendering in CI takes seconds a frame, so no more than it needs)
    if *frames == crate::settle(15) {
        crate::signal_ready(view);
    }
}
