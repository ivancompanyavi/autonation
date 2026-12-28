//! Draws the opening (`autonation_client::cinema`): its stage up in the town, the evening it plays in, the founder,
//! and what is drawn over the picture: the laptop's screen, the words and the black bars. Which shot is on, what is
//! said and how anything moves is decided there.

use autonation_client::cinema::{self, Evening, Page, Shown};
use autonation_client::{Command, room};
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::view::ColorGrading;
use bevy::text::LineHeight;
use bevy::ui_widgets::Button;

use crate::input::FrameSet;
use crate::look::{AMBIENT, SKY, WEB};
use crate::panels::{Latest, send};
use crate::theme::{self, DIM, EDGE, Face, LIGHT, RED, Skin, TEAL, YELLOW};
use crate::world::{DrawSet, ModelSet, Models};
use crate::{GameRes, MainCamera};

pub struct CinemaPlugin;

impl Plugin for CinemaPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (set_the_stage.after(ModelSet), spawn_layer))
            .add_systems(Update, find_parts)
            .add_systems(Update, (show_the_stage, move_parts, light_the_evening).in_set(DrawSet).after(FrameSet))
            .add_systems(Update, draw.after(crate::hud::update_hud));
        #[cfg(not(target_arch = "wasm32"))]
        app.add_systems(PostStartup, spawn_evening_air).add_systems(Update, change_the_air.in_set(DrawSet));
    }
}

// ------------------------------------------------------------------ the stage

/// What stands in the old office, and its lamps: there only while the opening is.
#[derive(Component)]
struct Stage;

/// The sign over the Garage's gate, and the shutter under it.
#[derive(Component)]
struct Hanging;

#[derive(Component)]
struct GateShutter;

/// A moving part, and where it was made.
#[derive(Component)]
struct StagePart(Transform);

fn set_the_stage(mut commands: Commands, models: Res<Models>) {
    let (pos, yaw) = cinema::OFFICE_AT;
    let office = Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw));
    for file in [cinema::OFFICE, cinema::LAPTOPS] {
        commands.spawn((WorldAssetRoot(models.get(file)), office, Visibility::Hidden, Stage));
    }
    for g in cinema::GLOWS {
        let [r, g_, b] = g.rgb;
        commands.spawn((
            PointLight { intensity: g.lumens, color: Color::linear_rgb(r, g_, b), range: g.reach, radius: 0.1, ..default() },
            Transform::from_translation(cinema::in_office(g.at)),
            Visibility::Hidden,
            Stage,
        ));
    }
    let (pos, yaw) = room::sign_place();
    let place = Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw));
    commands.spawn((WorldAssetRoot(models.get(cinema::SIGN)), place, Visibility::default(), Hanging));
    let gate = room::south_gate();
    let place = Transform::from_translation(gate.pos).with_rotation(Quat::from_rotation_y(gate.yaw));
    commands.spawn((WorldAssetRoot(models.get(gate.file)), place, Visibility::Hidden, GateShutter));
}

#[allow(clippy::type_complexity)]
fn find_parts(mut commands: Commands, added: Query<(Entity, &Name, &Transform), Added<Name>>, parents: Query<&ChildOf>, stage: Query<(), Or<(With<Stage>, With<Hanging>)>>) {
    for (e, name, rest) in &added {
        if name.starts_with("move_") && parents.iter_ancestors(e).any(|a| stage.contains(a)) {
            commands.entity(e).insert(StagePart(*rest));
        }
    }
}

#[allow(clippy::type_complexity)]
fn show_the_stage(
    game: Res<GameRes>,
    mut stage: Query<&mut Visibility, (With<Stage>, Without<GateShutter>)>,
    gate: Single<(&mut Transform, &mut Visibility), With<GateShutter>>,
) {
    let there = if cinema::evening(&game.0).is_some() { Visibility::Inherited } else { Visibility::Hidden };
    for mut vis in &mut stage {
        vis.set_if_neq(there);
    }
    let (mut at, mut vis) = gate.into_inner();
    let now = cinema::shutter(&game.0);
    vis.set_if_neq(if now.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    if let Some((place, up)) = now {
        at.translation = place.pos + Vec3::Y * up;
    }
}

fn move_parts(game: Res<GameRes>, mut parts: Query<(&StagePart, &Name, &mut Transform, &mut Visibility)>) {
    for (part, name, mut t, mut vis) in &mut parts {
        let pose = cinema::pose(name, &game.0);
        vis.set_if_neq(if pose.shown { Visibility::Inherited } else { Visibility::Hidden });
        let rest = &part.0;
        t.set_if_neq(Transform {
            translation: rest.translation + pose.shift,
            rotation: pose.turn * rest.rotation,
            scale: rest.scale * Vec3::new(pose.width, 1.0, 1.0),
        });
    }
}

// ------------------------------------------------------------------ the evening

/// Everything as it was by day.
struct Day {
    sun: Transform,
    light: DirectionalLight,
}

/// The sun goes down for the old office and is back at the cut to the morning. The clouds turn with it.
#[allow(clippy::type_complexity)]
fn light_the_evening(
    game: Res<GameRes>,
    mut day: Local<Option<Day>>,
    mut was: Local<Option<Evening>>,
    sun: Single<(&mut Transform, &mut DirectionalLight)>,
    mut around: ResMut<GlobalAmbientLight>,
    mut clear: ResMut<ClearColor>,
    mut lens: Single<&mut ColorGrading, With<MainCamera>>,
    mut clouds: Query<(&mut Transform, &MeshMaterial3d<StandardMaterial>), (With<crate::outdoors::Clouds>, Without<DirectionalLight>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    #[cfg(target_arch = "wasm32")] mut fog: Query<&mut bevy::pbr::DistanceFog>,
) {
    let now = cinema::evening(&game.0);
    let (mut at, mut light) = sun.into_inner();
    let day = day.get_or_insert_with(|| Day { sun: *at, light: light.clone() });
    if let Some(e) = &now {
        lens.global.exposure = e.exposure;
    }
    if *was == now {
        return;
    }
    *was = now;
    let toward = now.map_or(room::SUN_TOWARD, |e| e.sun);
    *at = now.map_or(day.sun, |e| Transform::default().looking_to(e.sun, Vec3::Y));
    *light = day.light.clone();
    around.brightness = AMBIENT;
    clear.0 = SKY;
    let mut tint = crate::outdoors::CLOUD_LIGHT;
    if let Some(e) = now {
        let [r, g, b] = e.rgb;
        // natively the air reddens it by itself, though not as much as a town's air
        light.illuminance = if WEB { e.lux } else { e.lux * 2.6 };
        light.color = if WEB { Color::linear_rgb(r, g, b) } else { Color::linear_rgb(1.0, 0.5 + g / 2.0, 0.5 + b / 2.0) };
        if WEB {
            around.brightness = e.ambient;
            clear.0 = Color::srgb(e.sky[0], e.sky[1], e.sky[2]);
        }
        tint = Color::linear_rgb(e.clouds[0], e.clouds[1], e.clouds[2]);
    }
    #[cfg(target_arch = "wasm32")]
    for mut f in &mut fog {
        f.color = clear.0;
    }
    for (mut dome, material) in &mut clouds {
        dome.rotation = crate::outdoors::clouds_facing(toward);
        if let Some(mut m) = materials.get_mut(&material.0) {
            m.base_color = tint;
        }
    }
}

/// The air of the town at dusk, and that of the office.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Component)]
struct EveningAir;

/// The engine takes eight volumes of light at a time, and the campus has them all. So in the evening its own are off.
#[cfg(not(target_arch = "wasm32"))]
fn spawn_evening_air(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    use bevy::light::{FogVolume, IrradianceVolume, LightProbe};
    // what there is of it is always the same: ask for a moment of it
    let mut look = autonation_client::Game::new(autonation_client::Start::Tutorial(1));
    look.hold_opening(cinema::SHOTS[0].name);
    let Some(e) = cinema::evening(&look) else { return };
    let volume = |[sky, side, ground]: [[f32; 3]; 3]| crate::room::even_light(sky.into(), side.into(), ground.into());
    let (lo, hi) = cinema::OFFICE_ROOM;
    let inside = Transform::from_translation(cinema::in_office((lo + hi) / 2.0)).with_rotation(Quat::from_rotation_y(cinema::OFFICE_AT.1)).with_scale(hi - lo + 0.1);
    commands.spawn((
        IrradianceVolume { voxels: images.add(volume(e.town)), intensity: crate::room::BAKED, ..default() },
        LightProbe { falloff: Vec3::splat(100.0) },
        Transform::from_scale(Vec3::splat(3000.0)),
        Visibility::Hidden,
        EveningAir,
    ));
    commands.spawn((IrradianceVolume { voxels: images.add(volume(e.room)), intensity: crate::room::BAKED, ..default() }, inside, Visibility::Hidden, EveningAir));
    commands.spawn((FogVolume { density_factor: e.dust, absorption: 0.05, scattering: 0.35, ..default() }, inside, Visibility::Hidden, EveningAir));
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::type_complexity)]
fn change_the_air(
    game: Res<GameRes>,
    mut own: Query<&mut Visibility, With<EveningAir>>,
    mut others: Query<&mut Visibility, (Or<(With<bevy::light::IrradianceVolume>, With<bevy::light::FogVolume>, With<bevy::light::EnvironmentMapLight>)>, Without<EveningAir>, Without<MainCamera>)>,
) {
    let evening = cinema::evening(&game.0).is_some();
    let want = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    for mut v in &mut own {
        v.set_if_neq(want(evening));
    }
    for mut v in &mut others {
        v.set_if_neq(want(!evening));
    }
}

// ------------------------------------------------------------------ over the picture

/// All of it, over every window but the frame readout.
#[derive(Component)]
struct Layer;

/// The parts that are filled anew when they change.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Over {
    Monitor,
    Words,
    Press,
    Skip,
}

#[derive(Component)]
struct Pointer;

#[derive(Component)]
struct Dark;

const LAYER: GlobalZIndex = GlobalZIndex(2);

/// The pointer every computer had: a black arrow with a white rim, one letter a pixel.
const ARROW: [&str; 19] = [
    "x           ", "xx          ", "xox         ", "xoox        ", "xooox       ", "xoooox      ", "xooooox     ", "xoooooox    ", "xooooooox   ", "xoooooooox  ",
    "xooooooooox ", "xooooooxxxxx", "xoooxoox    ", "xooxxoox    ", "xox  xoox   ", "xx   xoox   ", "x     xoox  ", "      xoox  ", "       xx   ",
];

fn arrow() -> Image {
    // four dots a pixel, so that it stays sharp in a big picture
    const DOTS: usize = 4;
    let (w, h) = (ARROW[0].len(), ARROW.len());
    let mut data = Vec::with_capacity(w * h * DOTS * DOTS * 4);
    for y in 0..h * DOTS {
        for x in 0..w * DOTS {
            data.extend(match ARROW[y / DOTS].as_bytes()[x / DOTS] {
                b'x' => [250, 250, 250, 255],
                b'o' => [15, 16, 20, 255],
                _ => [0; 4],
            });
        }
    }
    let size = Extent3d { width: (w * DOTS) as u32, height: (h * DOTS) as u32, depth_or_array_layers: 1 };
    let mut image = Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    image.sampler = ImageSampler::linear();
    image
}

fn absolute() -> Node {
    Node { position_type: PositionType::Absolute, ..default() }
}

fn spawn_layer(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let arrow = images.add(arrow());
    let bar = vh(cinema::BARS * 100.0);
    let through = Pickable::IGNORE;
    commands.spawn((Node { width: percent(100), height: percent(100), ..absolute() }, through, Visibility::Hidden, LAYER, Layer)).with_children(|l| {
        l.spawn((Node { width: percent(100), height: percent(100), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..absolute() }, through)).with_children(|m| {
            m.spawn((Node { overflow: Overflow::clip(), ..default() }, through, Over::Monitor));
        });
        l.spawn((ImageNode::new(arrow), Node { height: vh(4.4), aspect_ratio: Some(12.0 / 19.0), ..absolute() }, through, Pointer));
        l.spawn((Node { width: percent(100), height: percent(100), ..absolute() }, BackgroundColor(Color::BLACK), through, Dark));
        l.spawn((Node { top: px(0), width: percent(100), height: bar, ..absolute() }, BackgroundColor(Color::BLACK), through));
        l.spawn((Node { bottom: px(0), width: percent(100), height: bar, ..absolute() }, BackgroundColor(Color::BLACK), through));
        l.spawn((Node { bottom: vh(cinema::BARS * 100.0 + 4.5), width: percent(100), justify_content: JustifyContent::Center, ..absolute() }, through, Over::Words));
        l.spawn((Node { bottom: vh(cinema::BARS * 100.0 + 11.0), width: percent(100), justify_content: JustifyContent::Center, ..absolute() }, through, Over::Press));
        l.spawn((Node { bottom: px(0), right: vh(3.0), height: bar, align_items: AlignItems::Center, ..absolute() }, Over::Skip));
    });
}

/// Sizes on the laptop's screen: `u(1.0)` is a hundredth of its height.
#[derive(Clone, Copy)]
struct Unit(f32);

impl Unit {
    fn of(self, n: f32) -> Val {
        Val::Vh(n * self.0)
    }

    fn text(self, skin: &Skin, s: impl Into<String>, size: f32, face: Face, color: Color) -> theme::Lettering {
        let mut t = skin.text(s, size, face, color);
        t.1.font_size = FontSize::Vh(size * self.0);
        t
    }
}

const BLUE: Color = Color::srgb(0.10, 0.20, 0.34);
const PAPER: Color = Color::srgb(0.955, 0.955, 0.94);
const TITLE: Color = Color::srgb(0.80, 0.83, 0.87);
const PRINT: Color = Color::srgb(0.13, 0.14, 0.17);
const FOLDER: Color = Color::srgb(0.96, 0.76, 0.33);

fn folder(w: &mut ChildSpawnerCommands, skin: &Skin, u: Unit, name: &str, picked: bool) {
    let at = cinema::FOLDER_AT * 100.0;
    w.spawn(Node { left: percent(at.x), top: percent(at.y), width: px(0), height: px(0), justify_content: JustifyContent::Center, align_items: AlignItems::FlexStart, ..absolute() }).with_children(|p| {
        p.spawn(Node { flex_shrink: 0.0, margin: UiRect::top(u.of(-8.0)), align_items: AlignItems::Center, ..theme::column(0.0) }).with_children(|f| {
            f.spawn(Node { width: u.of(17.0), height: u.of(13.5), flex_shrink: 0.0, ..default() }).with_children(|b| {
                let part = |x, y, w, h| Node { left: u.of(x), top: u.of(y), width: u.of(w), height: u.of(h), border_radius: BorderRadius::all(u.of(0.8)), ..absolute() };
                b.spawn((part(0.0, 0.0, 7.5, 4.0), BackgroundColor(Color::srgb(0.80, 0.58, 0.18))));
                b.spawn((part(0.0, 1.8, 17.0, 11.0), BackgroundColor(Color::srgb(0.80, 0.58, 0.18))));
                b.spawn((part(0.0, 3.6, 17.0, 9.9), BackgroundColor(FOLDER)));
            });
            let back = if picked { Color::srgb(0.18, 0.45, 0.85) } else { Color::NONE };
            f.spawn((Node { margin: UiRect::top(u.of(1.6)), padding: UiRect::axes(u.of(1.6), u.of(0.5)), ..default() }, BackgroundColor(back)))
                .with_child((u.text(skin, name, 4.6, Face::Strong, LIGHT), TextLayout::no_wrap()));
        });
    });
}

/// A window with its title and the cross that closes it.
fn window(w: &mut ChildSpawnerCommands, skin: &Skin, u: Unit, title: &str, place: Node, fill: impl FnOnce(&mut ChildSpawnerCommands)) {
    w.spawn((Node { border: UiRect::all(u.of(0.3)), ..place }, BackgroundColor(PAPER), BorderColor::all(Color::srgb(0.45, 0.50, 0.57)))).with_children(|b| {
        b.spawn((
            Node { height: u.of(7.5), padding: UiRect::horizontal(u.of(2.4)), justify_content: JustifyContent::SpaceBetween, flex_shrink: 0.0, ..theme::row(0.0) },
            BackgroundColor(TITLE),
        ))
        .with_children(|t| {
            t.spawn(u.text(skin, title, 4.0, Face::Strong, PRINT));
            t.spawn((Node { width: u.of(4.2), height: u.of(4.2), border_radius: BorderRadius::all(u.of(0.7)), ..default() }, BackgroundColor(RED)));
        });
        fill(b);
    });
}

fn draw_page(w: &mut ChildSpawnerCommands, skin: &Skin, u: Unit, page: &Page) {
    let black = matches!(page, Page::Terminal(_) | Page::Say(_));
    let all = Node { width: percent(100), height: percent(100), ..absolute() };
    w.spawn((all, BackgroundColor(if black { Color::srgb(0.010, 0.014, 0.018) } else { BLUE }))).with_children(|s| match page {
        Page::Desktop { folder: name, picked } => folder(s, skin, u, name, *picked),
        Page::Text { title, head, body } => {
            folder(s, skin, u, head, true);
            let place = Node { left: percent(28), top: percent(7), width: percent(67), height: percent(86), ..theme::column(0.0) };
            window(s, skin, u, title, Node { position_type: PositionType::Absolute, ..place }, |b| {
                b.spawn(Node { padding: UiRect::axes(u.of(5.0), u.of(4.5)), row_gap: u.of(3.6), ..theme::column(0.0) }).with_children(|t| {
                    t.spawn(u.text(skin, format!("# {head}"), 6.0, Face::Type, PRINT));
                    let mut text = u.text(skin, *body, 3.45, Face::Type, PRINT);
                    text.3 = LineHeight::RelativeToFont(1.3);
                    t.spawn(text);
                });
            });
        }
        Page::Ask { title, text, answers, on } => {
            let place = Node { left: percent(17), top: percent(26), width: percent(66), height: percent(48), ..theme::column(0.0) };
            window(s, skin, u, title, Node { position_type: PositionType::Absolute, ..place }, |b| {
                b.spawn(Node { width: percent(100), margin: UiRect::top(u.of(6.0)), justify_content: JustifyContent::Center, ..default() }).with_child(u.text(skin, *text, 5.4, Face::Strong, PRINT));
            });
            for (i, answer) in answers.iter().enumerate() {
                let (at, half) = (cinema::ANSWERS_AT[i] * 100.0, cinema::ANSWER_HALF * 100.0);
                let here = *on == Some(i);
                let node = Node {
                    left: percent(at.x - half.x),
                    top: percent(at.y - half.y),
                    width: percent(half.x * 2.0),
                    height: percent(half.y * 2.0),
                    border: UiRect::all(u.of(0.4)),
                    border_radius: BorderRadius::all(u.of(1.2)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..absolute()
                };
                let edge = if here { Color::srgb(0.18, 0.45, 0.85) } else { Color::srgb(0.55, 0.58, 0.63) };
                let fill = if here { Color::srgb(0.80, 0.89, 1.0) } else { Color::srgb(0.88, 0.89, 0.90) };
                s.spawn((node, BackgroundColor(fill), BorderColor::all(edge))).with_child(u.text(skin, *answer, 5.0, Face::Strong, PRINT));
            }
        }
        Page::Terminal(text) => {
            let mut t = u.text(skin, text.clone(), 3.0, Face::Type, Color::srgb(0.55, 0.86, 0.88));
            t.3 = LineHeight::RelativeToFont(1.28);
            s.spawn((Node { left: u.of(2.5), bottom: u.of(2.0), ..absolute() }, t, TextLayout::no_wrap()));
        }
        Page::Say(text) => {
            s.spawn((Node { left: u.of(8.0), top: percent(44), ..absolute() }, u.text(skin, format!("{text}_"), 7.0, Face::Type, TEAL), TextLayout::no_wrap()));
        }
    });
}

/// Words on the picture: nobody's are a title, those of somebody have their name over them.
fn draw_words(w: &mut ChildSpawnerCommands, skin: &Skin, who: &str, text: &str) {
    let u = Unit(1.0);
    if who.is_empty() {
        w.spawn((u.text(skin, text, 5.6, Face::Sign, LIGHT), TextShadow::default()));
        return;
    }
    let back = Color::srgba(0.02, 0.025, 0.03, 0.72);
    w.spawn((Node { max_width: percent(86), padding: UiRect::axes(vh(3.0), vh(1.5)), align_items: AlignItems::Center, border_radius: BorderRadius::all(vh(0.8)), ..theme::column(0.0) }, BackgroundColor(back)))
        .with_children(|b| {
            let machine = who == cinema::VOICE;
            b.spawn(u.text(skin, who, 2.3, Face::Sign, if machine { TEAL } else { DIM }));
            b.spawn((u.text(skin, text, 3.7, if machine { Face::Type } else { Face::Body }, LIGHT), TextLayout::justify(Justify::Center)));
        });
}

fn draw(
    mut commands: Commands,
    latest: Res<Latest>,
    skin: Res<Skin>,
    mut was: Local<Option<Shown>>,
    layer: Single<&mut Visibility, With<Layer>>,
    mut parts: Query<(Entity, &Over, &mut Node), Without<Pointer>>,
    pointer: Single<(&mut Node, &mut Visibility), (With<Pointer>, Without<Layer>)>,
    mut dark: Single<&mut BackgroundColor, With<Dark>>,
) {
    let now = &latest.0.cinema;
    layer.into_inner().set_if_neq(if now.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    let Some(now) = now else {
        *was = None;
        return;
    };
    dark.set_if_neq(BackgroundColor(Color::BLACK.with_alpha(now.dark)));
    let height = now.monitor.as_ref().map_or(0.0, |m| m.0);
    let width = height * cinema::SCREEN.x / cinema::SCREEN.y;
    let (mut at, mut seen) = pointer.into_inner();
    seen.set_if_neq(if now.pointer.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    if let Some(p) = now.pointer {
        // the laptop's screen is in the middle of the picture
        let aspect = Val::Vw(50.0);
        (at.left, at.top) = (aspect, vh(50.0 + (p.y - 0.5) * height * 100.0));
        at.margin = UiRect::left(vh((p.x - 0.5) * width * 100.0));
    }
    for (e, over, mut node) in &mut parts {
        let last = was.as_ref();
        let changed = match over {
            Over::Monitor => last.is_none_or(|l| l.monitor != now.monitor),
            Over::Words => last.is_none_or(|l| l.line != now.line),
            Over::Press => last.is_none_or(|l| l.press != now.press),
            Over::Skip => last.is_none_or(|l| l.skip != now.skip),
        };
        if !changed {
            continue;
        }
        commands.entity(e).despawn_related::<Children>();
        let skin = &*skin;
        match over {
            Over::Monitor => {
                // a hair bigger, so that nothing of the model's shines round it
                (node.width, node.height) = (vh(width * 100.0 + 0.5), vh(height * 100.0 + 0.5));
                if let Some((_, page)) = &now.monitor {
                    commands.entity(e).with_children(|w| draw_page(w, skin, Unit(height), page));
                }
            }
            Over::Words => {
                if let Some((who, text)) = now.line {
                    commands.entity(e).with_children(|w| draw_words(w, skin, who, text));
                }
            }
            Over::Press => {
                if let Some(h) = &now.press {
                    commands.entity(e).with_children(|w| {
                        w.spawn((
                            Node { padding: UiRect::axes(px(22), px(12)), border: UiRect::top(px(3)), border_radius: BorderRadius::all(px(6)), ..theme::row(12.0) },
                            BackgroundColor(theme::WINDOW),
                            BorderColor { top: YELLOW, ..BorderColor::all(EDGE) },
                        ))
                        .with_children(|b| {
                            for key in &h.keys {
                                b.spawn((Node { padding: UiRect::axes(px(13), px(4)), border_radius: BorderRadius::all(px(5)), ..default() }, BackgroundColor(YELLOW)))
                                    .with_child(skin.text(key.clone(), 24.0, Face::Sign, theme::ON_YELLOW));
                            }
                            b.spawn(skin.text(h.does.clone(), 22.0, Face::Strong, LIGHT));
                        });
                    });
                }
            }
            Over::Skip => {
                commands.entity(e).with_children(|w| {
                    w.spawn((Button, Node { padding: UiRect::axes(px(10), px(6)), ..default() }, send(Command::SkipScene))).with_children(|b| skin.hint(b, &now.skip));
                });
            }
        }
    }
    *was = Some(now.clone());
}
