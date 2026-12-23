//! Draws a conversation (`autonation_client::talk`): who speaks, what they say and the replies, low on the screen
//! so that the person stays in view.

use autonation_client::talk::Conversation;
use bevy::input::touch::Touches;
use bevy::prelude::*;

use crate::panels::{Latest, spawn_button};
use crate::theme::{DIM, EDGE, Face, LIGHT, Skin, WINDOW, YELLOW, column, row};

/// The whole window, filled anew with every answer.
#[derive(Component)]
pub struct TalkWindow;

const WIDTH: f32 = 780.0;

pub fn spawn_talk(mut commands: Commands) {
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            bottom: px(24),
            justify_content: JustifyContent::Center,
            ..default()
        },
        Visibility::Hidden,
        TalkWindow,
    ));
}

fn draw(w: &mut ChildSpawnerCommands, skin: &Skin, c: &Conversation) {
    w.spawn((
        Node {
            width: px(WIDTH),
            max_width: percent(96),
            padding: UiRect::axes(px(24), px(18)),
            border: UiRect { top: px(3), ..UiRect::all(px(1)) },
            border_radius: BorderRadius::all(px(6)),
            ..column(14.0)
        },
        BackgroundColor(WINDOW),
        BorderColor { top: YELLOW, ..BorderColor::all(EDGE) },
    ))
    .with_children(|b| {
        b.spawn(Node { align_items: AlignItems::Baseline, ..row(12.0) }).with_children(|r| {
            r.spawn(skin.text(c.name.clone(), 24.0, Face::Sign, YELLOW));
            r.spawn(skin.text(c.role.clone(), 15.0, Face::Body, DIM));
        });
        b.spawn(skin.text(c.says.clone(), 19.0, Face::Body, LIGHT));
        b.spawn(column(6.0)).with_children(|list| c.replies.iter().for_each(|reply| spawn_button(list, skin, reply, percent(100))));
    });
}

pub fn update_talk(
    mut commands: Commands,
    latest: Res<Latest>,
    skin: Res<Skin>,
    mouse: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    mut shown: Local<Option<Conversation>>,
    window: Single<(Entity, &mut Visibility), With<TalkWindow>>,
) {
    let now = &latest.0.conversation;
    let (e, mut vis) = window.into_inner();
    vis.set_if_neq(if now.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    // a click is a press and a release on one button, so nothing is rebuilt in between
    let held = mouse.pressed(MouseButton::Left) || touches.iter().next().is_some();
    if *shown == *now || held && shown.is_some() && now.is_some() {
        return;
    }
    commands.entity(e).despawn_related::<Children>();
    if let Some(c) = now {
        commands.entity(e).with_children(|w| draw(w, &skin, c));
    }
    shown.clone_from(now);
}
