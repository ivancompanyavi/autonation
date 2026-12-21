//! Mirrors the game into the scene: the Blender models (glTF) that `models` names for each entity
//! and each item on a belt (shapes where a building has none), mood colours and alert signs, the build ghost,
//! the highlight and port markers. Everything it draws comes from `autonation_client::scene` and
//! `models`.

use std::collections::HashMap;

use autonation_client::models::{self, CELL, Ink, Part, Placed, Shape, belt_model, item_model, line_models, machine_model, machine_parts};
use autonation_client::scene::{self, ModelKey, Mood, PortMark, footprint_centre, yaw_of};
use autonation_client::{Game, View};
use autonation_sim::config::PortKind;
use autonation_sim::entities::size_of;
use bevy::prelude::*;

use crate::GameRes;
use crate::look::Palette;

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Spawned>()
            .add_systems(Startup, (setup_kit, load_models.in_set(ModelSet), spawn_markers).chain())
            .add_systems(Update, (sync_entities, sync_items, sync_moods, draw_tool).chain().in_set(DrawSet));
    }
}

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct DrawSet;

/// After this set, `Models` is there to draw with.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ModelSet;

#[derive(Resource)]
pub struct Kit {
    meshes: HashMap<Shape, Handle<Mesh>>,
}

impl Kit {
    fn mesh(&self, s: Shape) -> Handle<Mesh> {
        self.meshes[&s].clone()
    }
}

fn setup_kit(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let mut m = HashMap::new();
    m.insert(Shape::Cube, meshes.add(Cuboid::new(1.0, 1.0, 1.0)));
    m.insert(Shape::Sphere, meshes.add(Sphere::new(0.5)));
    m.insert(Shape::Cylinder, meshes.add(Cylinder::new(0.5, 1.0)));
    m.insert(Shape::Cone, meshes.add(Cone { radius: 0.5, height: 1.0 }));
    m.insert(Shape::Capsule, meshes.add(Capsule3d::new(0.5, 1.0)));
    m.insert(Shape::Torus, meshes.add(Torus::new(0.4, 0.5)));
    commands.insert_resource(Kit { meshes: m });
}

/// The Blender models, loaded once at start and shared by every copy.
#[derive(Resource)]
pub struct Models(HashMap<&'static str, Handle<WorldAsset>>);

impl Models {
    pub fn get(&self, file: &str) -> Handle<WorldAsset> {
        self.0[file].clone()
    }

    /// Every model and its textures has loaded (screenshots wait for this).
    pub fn ready(&self, server: &AssetServer) -> bool {
        self.0.values().all(|h| server.is_loaded_with_dependencies(h))
    }
}

fn load_models(mut commands: Commands, server: Res<AssetServer>) {
    let files = models::model_files().into_iter().map(|f| (f, server.load(GltfAssetLabel::Scene(0).from_asset(f)))).collect();
    commands.insert_resource(Models(files));
}

#[derive(Resource, Default)]
pub struct Spawned {
    entities: HashMap<u32, (Entity, ModelKey, Vec3, f32)>,
    items: HashMap<u32, Entity>,
}

/// A part that shows how the machine is doing: its own ink when working.
#[derive(Component)]
struct MoodPart {
    machine: u32,
    ink: Ink,
}

/// The red sign over a machine that needs the player.
#[derive(Component)]
struct AlertSign(u32);

#[derive(Component)]
struct ItemModel;

fn transform_of(p: &Part) -> Transform {
    Transform { translation: p.pos, rotation: p.rot, scale: p.scale }
}

/// Spawn the parts of a model under `parent`.
fn spawn_parts(parent: &mut ChildSpawnerCommands, kit: &Kit, pal: &Palette, parts: &[Part], machine: Option<u32>) {
    for p in parts {
        let t = transform_of(p);
        let mut e = parent.spawn((Mesh3d(kit.mesh(p.shape)), MeshMaterial3d(pal.ink(p.ink)), t));
        if p.mood
            && let Some(id) = machine
        {
            e.insert(MoodPart { machine: id, ink: p.ink });
        }
        if p.outline > 0.0 {
            parent.spawn((Mesh3d(kit.mesh(p.shape)), MeshMaterial3d(pal.outline.clone()), t.with_scale(t.scale * (1.0 + p.outline))));
        }
    }
}

fn sync_entities(
    mut commands: Commands,
    game: Res<GameRes>,
    kit: Res<Kit>,
    pal: Res<Palette>,
    models: Res<Models>,
    mut spawned: ResMut<Spawned>,
) {
    let drawn = scene::drawn(&game.0.sim);
    let want: HashMap<u32, &scene::Drawn> = drawn.iter().map(|d| (d.id, d)).collect();
    spawned.entities.retain(|id, (e, key, pos, yaw)| match want.get(id) {
        Some(d) if d.key == *key && d.pos == *pos && d.yaw == *yaw => true,
        _ => {
            commands.entity(*e).despawn();
            false
        }
    });
    for d in &drawn {
        if spawned.entities.contains_key(&d.id) {
            continue;
        }
        let pos = d.pos;
        let whole = |file: &'static str| vec![Placed { file, pos: Vec3::ZERO, yaw: 0.0 }];
        let (parts, machine, top, files) = match d.key {
            ModelKey::Machine(t) => {
                (machine_parts(t), Some(d.id), models::height(t.into()), machine_model(t).map(|m| whole(m.file)).unwrap_or_default())
            }
            ModelKey::Belt(tier) => (Vec::new(), None, 0.0, whole(belt_model(tier).file)),
            ModelKey::Line(kind, tier, links) => (Vec::new(), None, 0.0, line_models(kind, tier, links)),
        };
        let root = commands
            .spawn((Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(d.yaw)), Visibility::default()))
            .with_children(|p| {
                for f in &files {
                    p.spawn((WorldAssetRoot(models.get(f.file)), Transform::from_translation(f.pos).with_rotation(Quat::from_rotation_y(f.yaw))));
                }
                spawn_parts(p, &kit, &pal, &parts, machine);
                if let Some(id) = machine {
                    p.spawn((
                        Mesh3d(kit.mesh(Shape::Sphere)),
                        MeshMaterial3d(pal.ink(Ink::Red)),
                        Transform::from_xyz(0.0, top + 0.7, 0.0).with_scale(Vec3::splat(0.5)),
                        Visibility::Hidden,
                        AlertSign(id),
                    ));
                }
            })
            .id();
        spawned.entities.insert(d.id, (root, d.key, pos, d.yaw));
    }
}

fn sync_items(
    mut commands: Commands,
    game: Res<GameRes>,
    models: Res<Models>,
    mut spawned: ResMut<Spawned>,
    mut transforms: Query<&mut Transform, With<ItemModel>>,
) {
    let views = scene::items(&game.0.sim, game.0.alpha());
    let live: HashMap<u32, ()> = views.iter().map(|v| (v.id, ())).collect();
    spawned.items.retain(|id, e| {
        let keep = live.contains_key(id);
        if !keep {
            commands.entity(*e).despawn();
        }
        keep
    });
    for v in views {
        let place = Transform::from_translation(v.pos).with_rotation(Quat::from_rotation_y(v.yaw));
        if let Some(&e) = spawned.items.get(&v.id) {
            if let Ok(mut t) = transforms.get_mut(e) {
                *t = place;
            }
            continue;
        }
        let file = item_model(v.kind, v.looks_defective).file;
        let root = commands.spawn((place, Visibility::default(), ItemModel, WorldAssetRoot(models.get(file)))).id();
        spawned.items.insert(v.id, root);
    }
}

/// Machine faces and alert signs, a few times a second (statuses change slowly).
fn sync_moods(
    mut game: ResMut<GameRes>,
    pal: Res<Palette>,
    mut frames: Local<u32>,
    mut parts: Query<(&MoodPart, &mut MeshMaterial3d<StandardMaterial>)>,
    mut signs: Query<(&AlertSign, &mut Visibility)>,
) {
    *frames += 1;
    if *frames % 6 != 1 {
        return;
    }
    let moods: HashMap<u32, Mood> = scene::moods(&mut game.0.sim).into_iter().collect();
    for (part, mut mat) in &mut parts {
        let ink = match moods.get(&part.machine) {
            Some(Mood::Alert) => Ink::Red,
            _ => part.ink,
        };
        let want = pal.ink(ink);
        if mat.0 != want {
            mat.0 = want;
        }
    }
    for (sign, mut vis) in &mut signs {
        let want = if moods.get(&sign.0) == Some(&Mood::Alert) { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
    }
}

#[derive(Component)]
struct Ghost;
#[derive(Component)]
struct Highlight;
/// Port markers of the aimed building or the ghost; rebuilt when they change.
#[derive(Component)]
struct PortMarker;

#[derive(Resource, Default)]
struct ShownPorts(Vec<(i32, i32, i32)>);

fn spawn_markers(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, pal: Res<Palette>) {
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    commands.spawn((Mesh3d(cube.clone()), MeshMaterial3d(pal.ghost_ok.clone()), Transform::default(), Visibility::Hidden, Ghost));
    commands.spawn((Mesh3d(cube), MeshMaterial3d(pal.highlight.clone()), Transform::default(), Visibility::Hidden, Highlight));
    commands.insert_resource(ShownPorts::default());
}

fn port_ink(kind: PortKind) -> Ink {
    match kind {
        PortKind::In => Ink::Paper,
        PortKind::Out => Ink::Green,
        PortKind::Reject | PortKind::Bug => Ink::Red,
        PortKind::Power => Ink::Yellow,
        PortKind::Compute => Ink::Blue,
    }
}

fn draw_tool(
    mut commands: Commands,
    mut game: ResMut<GameRes>,
    params: Res<crate::ParamsRes>,
    kit: Res<Kit>,
    pal: Res<Palette>,
    mut shown: ResMut<ShownPorts>,
    markers: Query<Entity, With<PortMarker>>,
    mut ghost: Single<(&mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>), (With<Ghost>, Without<Highlight>)>,
    mut highlight: Single<(&mut Transform, &mut Visibility), (With<Highlight>, Without<Ghost>)>,
) {
    let g: &mut Game = &mut game.0;
    let (gt, gv, gm) = &mut *ghost;
    **gv = Visibility::Hidden;
    *highlight.1 = Visibility::Hidden;
    let mut marks: Vec<PortMark> = Vec::new();
    let mut key = Vec::new();
    if !params.0.recording() && g.view == View::Walk {
        if let (Some(ty), Some(anchor)) = (g.hand, g.target.anchor) {
            let size = size_of(ty);
            let h = models::height(ty).max(0.4);
            let c = footprint_centre(anchor.0, anchor.1, size);
            let along = if ty.machine().is_some() { yaw_of(g.dir) } else { 0.0 };
            **gt = Transform::from_translation(c + Vec3::Y * h / 2.0)
                .with_rotation(Quat::from_rotation_y(along))
                .with_scale(Vec3::new(size as f32 * CELL * 0.96, h, size as f32 * CELL * 0.96));
            gm.0 = if g.target.blocked.is_none() { pal.ghost_ok.clone() } else { pal.ghost_bad.clone() };
            **gv = Visibility::Visible;
            if let Some(m) = ty.machine() {
                marks = scene::ports_at(m, anchor.0, anchor.1, g.dir);
                key = vec![(anchor.0, anchor.1, g.dir as i32 + 10 * m.index() as i32)];
            }
        } else if let Some(id) = g.target.entity
            && let Some((x, y, size)) = scene::footprint(&g.sim, id)
        {
            let ty = g.sim.state().entities[&id].ty();
            let h = models::height(ty).max(0.4) + 0.1;
            let c = footprint_centre(x, y, size);
            *highlight.0 = Transform::from_translation(c + Vec3::Y * h / 2.0)
                .with_scale(Vec3::new(size as f32 * CELL + 0.1, h, size as f32 * CELL + 0.1));
            *highlight.1 = Visibility::Visible;
            marks = scene::port_marks(&g.sim, id);
            key = vec![(x, y, id as i32 * 4 + g.sim.state().entities[&id].dir() as i32 + 1_000_000)];
        }
    }
    if shown.0 == key {
        return;
    }
    shown.0 = key;
    for e in &markers {
        commands.entity(e).despawn();
    }
    for m in marks {
        let pos = m.pos;
        let (shape, scale) = match m.kind {
            PortKind::Power | PortKind::Compute => (Shape::Cube, Vec3::new(0.35, 0.12, 0.35)),
            _ => (Shape::Cone, Vec3::new(0.7, 0.12, 0.5)),
        };
        // Cones point out of the building for outputs and in for inputs.
        let flip = if m.kind == PortKind::In { std::f32::consts::PI } else { 0.0 };
        let rot = Quat::from_rotation_y(m.yaw + flip) * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        commands.spawn((
            Mesh3d(kit.mesh(shape)),
            MeshMaterial3d(pal.ink(port_ink(m.kind))),
            Transform::from_translation(pos).with_rotation(if shape == Shape::Cone { rot } else { Quat::IDENTITY }).with_scale(scale),
            PortMarker,
        ));
    }
}
