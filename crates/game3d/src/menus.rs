//! Draws the title screen, the pause menu and the screens behind them, as `autonation_client::menu`
//! describes them. Each is rebuilt when what it shows changes, and never during a click.

use autonation_client::hud::Tone;
use autonation_client::icons::{Icon, Sign};
use autonation_client::menu::{Block, DialRow, Home, KeyColumn, KeyRow, Screen};
use bevy::input::touch::Touches;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::Button;

use crate::hud::Scrolls;
use crate::panels::{Latest, draw_sections, send, spawn_button};
use crate::theme::{self, DIM, EDGE, FAINT, Face, LIGHT, Lights, ON_YELLOW, RAISED, RAISED_OVER, RED, Skin, WELL, WINDOW, YELLOW, bar, column, row};

/// Everything a menu draws goes in here.
#[derive(Component)]
pub struct MenuLayer;

/// The part of a page that scrolls.
#[derive(Component)]
pub struct MenuBody;

/// Over the bars and cards of the game, under its notices.
const LAYER: GlobalZIndex = GlobalZIndex(2);

pub fn spawn_menus(mut commands: Commands) {
    commands.spawn((
        Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
        Visibility::Hidden,
        LAYER,
        MenuLayer,
    ));
}

pub fn update_menus(
    mut commands: Commands,
    latest: Res<Latest>,
    skin: Res<Skin>,
    mouse: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    mut layer: Single<(Entity, &mut Visibility), With<MenuLayer>>,
    scrolled: Query<&ScrollPosition, With<MenuBody>>,
    mut shown: Local<Option<Screen>>,
) {
    let want = &latest.0.menu;
    if *shown == *want {
        return;
    }
    // a click is a press and a release on one button, so nothing is rebuilt in between
    let held = mouse.pressed(MouseButton::Left) || touches.iter().next().is_some();
    if held && shown.is_some() && want.is_some() {
        return;
    }
    let (e, visible) = &mut *layer;
    **visible = if want.is_some() { Visibility::Inherited } else { Visibility::Hidden };
    commands.entity(*e).despawn_related::<Children>();
    if let Some(s) = want {
        // a page that only changed stays where it was scrolled to
        let same = shown.as_ref().is_some_and(|was| was.title == s.title);
        let at = scrolled.iter().next().filter(|_| same).cloned().unwrap_or_default();
        commands.entity(*e).with_children(|w| draw(w, &skin, s, at));
    }
    *shown = want.clone();
}

fn draw(w: &mut ChildSpawnerCommands, skin: &Skin, s: &Screen, at: ScrollPosition) {
    match (s.home, s.narrow) {
        (Home::Title, true) => title(w, skin, s),
        _ => window(w, skin, s, at),
    }
}

/// The title: a dark column at the left, and the Garage behind it.
fn title(w: &mut ChildSpawnerCommands, skin: &Skin, s: &Screen) {
    w.spawn((
        Node {
            width: px(470),
            max_width: percent(100),
            height: percent(100),
            padding: UiRect::axes(px(48), px(44)),
            border: UiRect::right(px(3)),
            justify_content: JustifyContent::Center,
            ..column(26.0)
        },
        BackgroundColor(WINDOW.with_alpha(0.93)),
        BorderColor { right: YELLOW, ..BorderColor::all(Color::NONE) },
    ))
    .with_children(|c| {
        c.spawn(column(4.0)).with_children(|t| {
            t.spawn((skin.text(s.title.to_uppercase(), 76.0, Face::Sign, YELLOW), TextLayout::no_wrap()));
            t.spawn(skin.text(s.subtitle.clone(), 18.0, Face::Body, LIGHT));
        });
        blocks(c, skin, &s.blocks);
        c.spawn(skin.text(s.footnote.clone(), 13.0, Face::Body, FAINT));
    });
}

/// A window in the middle, over the dimmed game.
fn window(w: &mut ChildSpawnerCommands, skin: &Skin, s: &Screen, at: ScrollPosition) {
    w.spawn((
        Node {
            width: percent(100),
            height: percent(100),
            padding: UiRect::axes(px(0), px(36)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.025, 0.03, 0.62)),
    ))
    .with_children(|w| {
        w.spawn((
            Node {
                width: px(if s.narrow { 420.0 } else { 1000.0 }),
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
                Node { padding: UiRect::axes(px(20), px(10)), justify_content: JustifyContent::SpaceBetween, flex_shrink: 0.0, min_height: px(56), ..row(20.0) },
                BackgroundColor(WELL),
            ))
            .with_children(|t| {
                t.spawn(column(1.0)).with_children(|t| {
                    t.spawn(skin.text(s.title.to_uppercase(), 26.0, Face::Sign, LIGHT));
                    if !s.subtitle.is_empty() {
                        t.spawn(skin.text(s.subtitle.clone(), 14.0, Face::Body, DIM));
                    }
                });
                if let Some(back) = &s.back {
                    spawn_button(t, skin, back, Val::Auto);
                }
            });
            f.spawn((Node { padding: UiRect::axes(px(20), px(18)), overflow: Overflow::scroll_y(), min_height: px(0), ..column(18.0) }, Scrolls, MenuBody, at))
                .with_children(|b| {
                    b.spawn(Node { flex_shrink: 0.0, ..column(18.0) }).with_children(|b| blocks(b, skin, &s.blocks));
                });
        });
    });
}

fn blocks(w: &mut ChildSpawnerCommands, skin: &Skin, blocks: &[Block]) {
    for b in blocks {
        match b {
            Block::Say(text, tone) => {
                let color = if *tone == Tone::Plain { LIGHT } else { theme::tone(*tone) };
                w.spawn(skin.text(text.clone(), 16.0, Face::Body, color));
            }
            Block::Dials(rows) => {
                w.spawn(column(8.0)).with_children(|c| rows.iter().for_each(|r| dial(c, skin, r)));
            }
            Block::Keys(columns) => {
                w.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(20), row_gap: px(18), align_items: AlignItems::Start, ..default() })
                    .with_children(|c| columns.iter().for_each(|k| key_column(c, skin, k)));
            }
            Block::Buttons(s) => draw_sections(w, skin, std::slice::from_ref(s)),
            Block::Field { label, text } => {
                w.spawn(column(6.0)).with_children(|c| {
                    c.spawn(skin.label(label, YELLOW));
                    c.spawn((
                        Node { padding: UiRect::axes(px(14), px(10)), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(4)), ..row(2.0) },
                        BackgroundColor(WELL),
                        BorderColor::all(YELLOW),
                    ))
                    .with_children(|f| {
                        f.spawn((skin.text(text.clone(), 22.0, Face::Strong, LIGHT), TextLayout::no_wrap()));
                        f.spawn((Node { width: px(2), height: px(24), ..default() }, BackgroundColor(YELLOW)));
                    });
                });
            }
        }
    }
}

/// A surface to click: raised, and lighter under the pointer.
fn raised(rest: Color, over: Color, node: Node) -> impl Bundle {
    let node = Node { border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(4)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..node };
    (Button, Hovered::default(), Lights { rest, over }, node, BackgroundColor(rest), BorderColor::all(EDGE))
}

/// A setting: its name at the left, its value and what changes it at the right.
fn dial(w: &mut ChildSpawnerCommands, skin: &Skin, d: &DialRow) {
    let r = &d.reading;
    w.spawn((
        Node {
            padding: UiRect::axes(px(14), px(7)),
            min_height: px(54),
            border_radius: BorderRadius::all(px(4)),
            justify_content: JustifyContent::SpaceBetween,
            ..row(20.0)
        },
        BackgroundColor(WELL),
    ))
    .with_children(|c| {
        c.spawn(column(1.0)).with_children(|t| {
            t.spawn(skin.text(r.label, 17.0, Face::Strong, LIGHT));
            if !r.detail.is_empty() {
                t.spawn(skin.text(r.detail, 14.0, Face::Body, DIM));
            }
        });
        if let Some(on) = r.switch {
            let (rest, over, ink) = if on { (YELLOW, YELLOW, ON_YELLOW) } else { (RAISED, RAISED_OVER, LIGHT) };
            c.spawn((raised(rest, over, Node { width: px(90), height: px(36), flex_shrink: 0.0, ..default() }), send(d.more.clone())))
                .with_child(skin.text(r.value.clone(), 16.0, Face::Strong, ink));
            return;
        }
        c.spawn(Node { flex_shrink: 0.0, ..row(8.0) }).with_children(|s| {
            let step = |s: &mut ChildSpawnerCommands, sign: &str, can: bool, command: &autonation_client::Command| {
                let (over, ink) = if can { (RAISED_OVER, LIGHT) } else { (RAISED, FAINT) };
                let mut b = s.spawn(raised(RAISED, over, Node { width: px(40), height: px(36), ..default() }));
                if can {
                    b.insert(send(command.clone()));
                }
                b.with_child(skin.text(sign, 20.0, Face::Strong, ink));
            };
            step(s, "-", r.ends.0, &d.less);
            s.spawn(Node { width: px(190), align_items: AlignItems::Center, ..column(5.0) }).with_children(|v| {
                v.spawn(skin.text(r.value.clone(), 17.0, Face::Strong, LIGHT));
                if let Some(share) = r.share {
                    v.spawn(Node { width: percent(100), ..column(0.0) }).with_children(|b| bar(b, share, 5.0, YELLOW));
                }
            });
            step(s, "+", r.ends.1, &d.more);
        });
    });
}

fn key_column(w: &mut ChildSpawnerCommands, skin: &Skin, k: &KeyColumn) {
    w.spawn(Node { width: px(300), ..column(5.0) }).with_children(|c| {
        c.spawn(skin.label(k.title, YELLOW));
        for r in &k.rows {
            key_row(c, skin, r);
        }
    });
}

fn key_row(w: &mut ChildSpawnerCommands, skin: &Skin, r: &KeyRow) {
    let wrong = !r.note.is_empty();
    w.spawn((
        Node { padding: UiRect::axes(px(10), px(4)), min_height: px(38), border_radius: BorderRadius::all(px(4)), justify_content: JustifyContent::SpaceBetween, ..row(8.0) },
        BackgroundColor(WELL),
    ))
    .with_children(|c| {
        c.spawn(column(0.0)).with_children(|t| {
            t.spawn(skin.text(r.does, 15.0, Face::Strong, LIGHT));
            if wrong {
                t.spawn(row(5.0)).with_children(|n| {
                    n.spawn(skin.icon(Icon::Sign(Sign::Warning), 13.0, RED));
                    n.spawn(skin.text(r.note.clone(), 13.0, Face::Body, RED));
                });
            }
        });
        let (rest, over, ink) = if r.listening { (YELLOW, YELLOW, ON_YELLOW) } else { (RAISED, RAISED_OVER, if wrong { RED } else { LIGHT }) };
        let node = Node { min_width: px(64), height: px(30), padding: UiRect::axes(px(10), px(0)), flex_shrink: 0.0, ..default() };
        c.spawn((raised(rest, over, node), send(r.command.clone()))).with_child((skin.text(r.cap.clone(), 15.0, Face::Sign, ink), TextLayout::no_wrap()));
    });
}
