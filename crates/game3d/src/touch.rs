//! Draws the touch controls that `autonation_client::touch` lays out: the on-screen buttons and
//! the move stick. Which finger does what is decided there; this only reads Bevy's touches and
//! draws circles.

use autonation_client::touch::{Button, Phase, Touch, TouchButton, TouchPad, button_size};
use autonation_client::View;
use bevy::input::touch::Touches;
use bevy::prelude::*;

use crate::GameRes;
use crate::theme::{Face, LIGHT, ON_YELLOW, Skin, YELLOW};

pub struct TouchPlugin;

impl Plugin for TouchPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Pad>().add_systems(Startup, spawn_layer).add_systems(Update, draw.after(crate::input::FrameSet));
    }
}

/// The fingers on the screen, and how far to scroll an open window this frame.
#[derive(Resource, Default)]
pub struct Pad {
    pub pad: TouchPad,
    pub scroll: f32,
}

/// Bevy's touches this frame, as the client's touch events.
pub fn read(touches: &Touches) -> Vec<Touch> {
    let mut out = Vec::new();
    for t in touches.iter_just_pressed() {
        out.push(Touch { id: t.id(), phase: Phase::Start, pos: t.position() });
    }
    for t in touches.iter() {
        if !touches.just_pressed(t.id()) && t.delta() != Vec2::ZERO {
            out.push(Touch { id: t.id(), phase: Phase::Move, pos: t.position() });
        }
    }
    for t in touches.iter_just_released().chain(touches.iter_just_canceled()) {
        out.push(Touch { id: t.id(), phase: Phase::End, pos: t.position() });
    }
    out
}

#[derive(Component)]
struct Layer;
#[derive(Component)]
struct Buttons;
#[derive(Component)]
struct StickRing;
#[derive(Component)]
struct StickKnob;

/// See-through, so the thumbs hide less of the floor.
const FILL: Color = Color::srgba(0.070, 0.082, 0.098, 0.62);
const RIM: Color = Color::srgba(1.0, 1.0, 1.0, 0.35);

fn circle(centre: Vec2, radius: f32, scale: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px((centre.x - radius) / scale),
        top: px((centre.y - radius) / scale),
        width: px(2.0 * radius / scale),
        height: px(2.0 * radius / scale),
        border: UiRect::all(px(2)),
        border_radius: BorderRadius::MAX,
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    }
}

fn spawn_layer(mut commands: Commands) {
    commands
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
            Pickable::IGNORE,
            Visibility::Hidden,
            Layer,
        ))
        .with_children(|l| {
            l.spawn((Node { position_type: PositionType::Absolute, ..default() }, Pickable::IGNORE, Buttons));
            l.spawn((Node::default(), BackgroundColor(Color::NONE), BorderColor::all(RIM), Pickable::IGNORE, Visibility::Hidden, StickRing));
            l.spawn((Node::default(), BackgroundColor(FILL), BorderColor::all(RIM), Pickable::IGNORE, Visibility::Hidden, StickKnob));
        });
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn draw(
    mut commands: Commands,
    pad: Res<Pad>,
    game: Res<GameRes>,
    window: Single<&Window>,
    scale: Res<UiScale>,
    skin: Res<Skin>,
    mut shown: Local<Vec<TouchButton>>,
    mut layer: Query<&mut Visibility, (With<Layer>, Without<StickRing>, Without<StickKnob>)>,
    buttons: Query<Entity, With<Buttons>>,
    mut ring: Query<(&mut Node, &mut Visibility), (With<StickRing>, Without<Layer>, Without<StickKnob>)>,
    mut knob: Query<(&mut Node, &mut Visibility), (With<StickKnob>, Without<Layer>, Without<StickRing>)>,
) {
    if !pad.pad.active {
        return;
    }
    for mut v in &mut layer {
        *v = Visibility::Inherited;
    }
    let screen = Vec2::new(window.width(), window.height());
    let s = scale.0;
    let g = &game.0;
    // the opening has a button of its own
    let layout = if g.scene.is_some() { Vec::new() } else { TouchPad::layout(screen, g.view, g.covered()) };
    if *shown != layout || scale.is_changed() {
        for b in &buttons {
            commands.entity(b).despawn_related::<Children>();
            commands.entity(b).with_children(|c| {
                for btn in &layout {
                    // the main button stands out
                    let (fill, ink) = if btn.button == Button::Build { (YELLOW.with_alpha(0.85), ON_YELLOW) } else { (FILL, LIGHT) };
                    c.spawn((circle(btn.centre, btn.radius, s), BackgroundColor(fill), BorderColor::all(RIM), Pickable::IGNORE))
                        .with_child((skin.text(btn.label, 16.0, Face::Sign, ink), Pickable::IGNORE));
                }
            });
        }
        *shown = layout;
    }
    let stick = pad.pad.stick().filter(|_| g.view == View::Walk || g.view == View::Overhead);
    let reach = button_size(screen) * 1.2;
    if let Ok((mut n, mut v)) = ring.single_mut() {
        match stick {
            Some((origin, _)) => {
                *n = circle(origin, reach, s);
                *v = Visibility::Inherited;
            }
            None => *v = Visibility::Hidden,
        }
    }
    if let Ok((mut n, mut v)) = knob.single_mut() {
        match stick {
            Some((origin, pos)) => {
                let at = origin + (pos - origin).clamp_length_max(reach);
                *n = circle(at, reach * 0.4, s);
                *v = Visibility::Inherited;
            }
            None => *v = Visibility::Hidden,
        }
    }
}
