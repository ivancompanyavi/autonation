//! How the interface looks (the clean industrial style of the models): graphite panels, white condensed
//! lettering like the signs on a factory wall, the yellow of the railings for what matters and the
//! teal of the cladding for the narrator. The typeface is Barlow (`assets/fonts`, Open Font License);
//! computers write in Courier Prime (the same licence).
//! Sizes are in the HUD's design pixels (`autonation_client::hud::ui_scale`).

use std::collections::HashMap;

use autonation_client::hud::{KeyHint, Need, Tone};
use autonation_client::icons::Icon;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::text::LineHeight;

pub const PANEL: Color = Color::srgba(0.070, 0.082, 0.098, 0.955);
pub const WINDOW: Color = Color::srgba(0.070, 0.082, 0.098, 0.995);
/// Title strips and the wells that numbers and bars sit in.
pub const WELL: Color = Color::srgba(0.030, 0.037, 0.045, 0.75);
pub const RAISED: Color = Color::srgb(0.135, 0.155, 0.180);
pub const RAISED_OVER: Color = Color::srgb(0.200, 0.228, 0.262);
pub const FLAT: Color = Color::srgb(0.090, 0.104, 0.122);
pub const EDGE: Color = Color::srgb(0.235, 0.268, 0.305);
pub const LIGHT: Color = Color::srgb(0.940, 0.950, 0.955);
pub const DIM: Color = Color::srgb(0.660, 0.700, 0.735);
pub const FAINT: Color = Color::srgb(0.470, 0.510, 0.550);
pub const YELLOW: Color = Color::srgb(0.985, 0.745, 0.180);
pub const TEAL: Color = Color::srgb(0.380, 0.800, 0.810);
pub const GREEN: Color = Color::srgb(0.460, 0.830, 0.510);
pub const RED: Color = Color::srgb(1.000, 0.470, 0.400);
/// Lettering on yellow.
pub const ON_YELLOW: Color = Color::srgb(0.080, 0.070, 0.040);

pub fn tone(t: Tone) -> Color {
    match t {
        Tone::Plain => DIM,
        Tone::Good => GREEN,
        Tone::Warn => YELLOW,
        Tone::Bad => RED,
    }
}

/// What makes up a piece of text.
pub type Lettering = (Text, TextFont, TextColor, LineHeight);

#[derive(Clone, Copy)]
pub enum Face {
    /// running text
    Body,
    /// names and numbers
    Strong,
    /// titles, labels and keys: condensed
    Sign,
    /// what a computer writes, letter by letter
    Type,
}

/// The fonts and icons, loaded once.
#[derive(Resource)]
pub struct Skin {
    fonts: [Handle<Font>; 4],
    icons: HashMap<Icon, Handle<Image>>,
}

pub fn load(mut commands: Commands, server: Res<AssetServer>) {
    commands.insert_resource(Skin {
        fonts: ["fonts/Barlow-Regular.ttf", "fonts/Barlow-SemiBold.ttf", "fonts/BarlowCondensed-SemiBold.ttf", "fonts/CourierPrime-Bold.ttf"].map(|f| server.load(f)),
        icons: Icon::all().into_iter().map(|i| (i, server.load(i.file()))).collect(),
    });
}

impl Skin {
    pub fn text(&self, s: impl Into<String>, size: f32, face: Face, color: Color) -> Lettering {
        let line = if matches!(face, Face::Body) { 1.32 } else { 1.15 };
        (
            Text::new(s),
            TextFont { font: self.fonts[face as usize].clone().into(), font_size: FontSize::Px(size), ..default() },
            TextColor(color),
            LineHeight::RelativeToFont(line),
        )
    }

    /// A small label in capitals.
    pub fn label(&self, s: &str, color: Color) -> Lettering {
        self.text(s.to_uppercase(), 13.0, Face::Sign, color)
    }

    /// An icon in a square of `size`; signs are tinted, pictures of models keep their colours.
    pub fn icon(&self, icon: Icon, size: f32, tint: Color) -> (ImageNode, Node) {
        let color = if matches!(icon, Icon::Sign(_)) { tint } else { Color::WHITE.with_alpha(tint.alpha()) };
        (ImageNode { color, image: self.icons[&icon].clone(), ..default() }, Node { width: px(size), height: px(size), flex_shrink: 0.0, ..default() })
    }

    /// A key as a key cap, or a gesture in the same shape.
    pub fn key(&self, w: &mut ChildSpawnerCommands, key: &str) {
        w.spawn((
            Node {
                min_width: px(21),
                height: px(21),
                padding: UiRect::axes(px(6), px(0)),
                border: UiRect { bottom: px(2), ..UiRect::all(px(1)) },
                border_radius: BorderRadius::all(px(4)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_shrink: 0.0,
                ..default()
            },
            BackgroundColor(RAISED),
            BorderColor::all(FAINT),
        ))
        .with_child(self.text(key, 13.0, Face::Sign, LIGHT));
    }

    /// The caps of a hint, then what they do.
    pub fn hint(&self, w: &mut ChildSpawnerCommands, h: &KeyHint) {
        w.spawn(row(8.0)).with_children(|r| {
            r.spawn(row(3.0)).with_children(|k| {
                for (i, key) in h.keys.iter().enumerate() {
                    if h.range && i > 0 {
                        k.spawn(self.text("to", 13.0, Face::Sign, DIM));
                    }
                    self.key(k, key);
                }
            });
            r.spawn(self.text(h.does.clone(), 14.0, Face::Body, LIGHT));
        });
    }

    /// "What   how much" on one line, at both ends of it.
    pub fn fact(&self, w: &mut ChildSpawnerCommands, what: &str, much: &str) {
        w.spawn(Node { justify_content: JustifyContent::SpaceBetween, column_gap: px(14), ..default() }).with_children(|r| {
            r.spawn((self.text(what, 14.0, Face::Body, DIM), no_shrink()));
            r.spawn((self.text(much, 14.0, Face::Strong, LIGHT), TextLayout::justify(Justify::Right)));
        });
    }
}

fn no_shrink() -> Node {
    Node { flex_shrink: 0.0, ..default() }
}

/// Things side by side, centred on one line.
pub fn row(gap: f32) -> Node {
    Node { align_items: AlignItems::Center, column_gap: px(gap), ..default() }
}

/// Things below each other.
pub fn column(gap: f32) -> Node {
    Node { flex_direction: FlexDirection::Column, row_gap: px(gap), ..default() }
}

/// The surface of a HUD card. `accent` is the bar on its left edge.
pub fn card(accent: Color) -> impl Bundle {
    (BackgroundColor(PANEL), BorderColor { left: accent, ..BorderColor::all(Color::NONE) })
}

/// The layout every card shares, on top of `node`'s position and size.
pub fn card_node(node: Node) -> Node {
    Node {
        padding: UiRect::axes(px(14), px(10)),
        border: UiRect::left(px(3)),
        border_radius: BorderRadius::all(px(4)),
        flex_direction: FlexDirection::Column,
        ..node
    }
}

/// A bar filled to `share`.
pub fn bar(w: &mut ChildSpawnerCommands, share: f32, height: f32, color: Color) {
    w.spawn((
        Node { height: px(height), border_radius: BorderRadius::all(px(2)), overflow: Overflow::clip(), flex_shrink: 0.0, ..default() },
        BackgroundColor(RAISED_OVER),
    ))
    .with_child((Node { width: percent(share.clamp(0.0, 1.0) * 100.0), height: percent(100), ..default() }, BackgroundColor(color)));
}

/// One thing a pitch asks for: its picture, how much of it is there, and a bar that turns green when it is met.
pub fn need(w: &mut ChildSpawnerCommands, skin: &Skin, n: &Need, ink: Color, on_yellow: bool) {
    w.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(10.0) }).with_children(|r| {
        r.spawn(row(6.0)).with_children(|l| {
            l.spawn(skin.icon(n.icon, 17.0, ink));
            l.spawn(skin.text(n.what.clone(), 14.0, Face::Body, ink));
        });
        r.spawn(skin.text(n.amount.clone(), 14.0, Face::Strong, ink));
    });
    if !on_yellow {
        bar(w, n.share, 6.0, need_color(n));
    }
}

pub fn need_color(n: &Need) -> Color {
    if n.met() { GREEN } else { YELLOW }
}

/// A surface that lights up under the pointer.
#[derive(Component)]
pub struct Lights {
    pub rest: Color,
    pub over: Color,
}

pub fn light_up(mut all: Query<(&Lights, &Hovered, &mut BackgroundColor), Changed<Hovered>>) {
    for (l, hovered, mut color) in &mut all {
        color.0 = if hovered.get() { l.over } else { l.rest };
    }
}
