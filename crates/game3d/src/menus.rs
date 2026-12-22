//! Draws the title screen, the pause menu and the screens behind them, as `autonation_client::menu`
//! describes them. Each is rebuilt when what it shows changes, and never during a click.

use autonation_client::menu::{Block, Home, Screen};
use bevy::input::touch::Touches;
use bevy::prelude::*;

use crate::hud::Scrolls;
use crate::panels::{Latest, draw_sections, spawn_button};
use crate::theme::{DIM, EDGE, FAINT, Face, LIGHT, Skin, WELL, WINDOW, YELLOW, column, row};

/// Everything a menu draws goes in here.
#[derive(Component)]
pub struct MenuLayer;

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
        commands.entity(*e).with_children(|w| draw(w, &skin, s));
    }
    *shown = want.clone();
}

fn draw(w: &mut ChildSpawnerCommands, skin: &Skin, s: &Screen) {
    match (s.home, s.narrow) {
        (Home::Title, true) => title(w, skin, s),
        _ => window(w, skin, s),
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
fn window(w: &mut ChildSpawnerCommands, skin: &Skin, s: &Screen) {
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
            f.spawn((Node { padding: UiRect::axes(px(20), px(18)), overflow: Overflow::scroll_y(), min_height: px(0), ..column(18.0) }, Scrolls))
                .with_children(|b| {
                    b.spawn(Node { flex_shrink: 0.0, ..column(18.0) }).with_children(|b| blocks(b, skin, &s.blocks));
                });
        });
    });
}

fn blocks(w: &mut ChildSpawnerCommands, skin: &Skin, blocks: &[Block]) {
    for b in blocks {
        match b {
            Block::Say(text) => {
                w.spawn(skin.text(text.clone(), 16.0, Face::Body, LIGHT));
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
