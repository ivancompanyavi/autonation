//! Mirrors the game into the scene (`motion` moves it): the Blender models (glTF) that `models` names for each entity
//! and each item on a belt (shapes where a building has none), mood colours and alert signs, the build ghost,
//! the highlight and port markers. Everything it draws comes from `autonation_client::scene` and
//! `models`.

use std::collections::HashMap;

use autonation_client::models::{self, Ink, Part, Placed, Shape, belt_model, fittings, item_model, line_models, machine_model, machine_parts};
use autonation_client::people::{crew, hired};
use autonation_client::scene::{self, ModelKey, Mood, PortMark};
use autonation_client::{room, shop};
use autonation_client::surroundings::{self, Detail};
use autonation_sim::config::{PortKind, building};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use crate::room::OnFloor;
use crate::GameRes;
use crate::look::{Palette, WEB};
use crate::motion::{Belt, Mover, Person};
use crate::still::Still;

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Spawned>()
            .add_systems(Startup, (setup_kit, load_models.in_set(ModelSet), spawn_markers).chain())
            .add_systems(Update, ((sync_entities, sync_items).chain().in_set(EntitySync), sync_moods, draw_tool, tint_ghost).chain().in_set(DrawSet));
    }
}

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct DrawSet;

/// After this set, everything the sim has is spawned and in its place.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct EntitySync;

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

    /// How many of the models are as `like` asks, and how many there are.
    pub fn count(&self, like: impl Fn(bevy::asset::UntypedAssetId) -> bool) -> (usize, usize) {
        (self.0.values().filter(|h| like(h.id().untyped())).count(), self.0.len())
    }

    /// Every model and its textures has loaded (screenshots wait for this).
    pub fn ready(&self, server: &AssetServer) -> bool {
        self.0.values().all(|h| server.is_loaded_with_dependencies(h))
    }
}

fn load_models(mut commands: Commands, server: Res<AssetServer>) {
    let around = surroundings::model_files(if WEB { Detail::All } else { Detail::Rich });
    let files = models::model_files().into_iter().chain(around).map(|f| (f, server.load(GltfAssetLabel::Scene(0).from_asset(f)))).collect();
    commands.insert_resource(Models(files));
}

#[derive(Resource, Default)]
pub struct Spawned {
    entities: HashMap<u32, (Entity, ModelKey, Vec3, f32)>,
    /// with the model file each one shows
    items: HashMap<u32, (Entity, &'static str)>,
}

/// A part that shows how the machine is doing: its own ink when working, yellow when it waits or is slow,
/// red when it needs the player.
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

/// Buildings, belts and lines this near each other (metres) are drawn as one.
const TOGETHER: f32 = 32.0;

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
        let workers = if let ModelKey::Machine(t) = d.key { crew(t) } else { &[] };
        let (parts, machine, top, files) = match d.key {
            ModelKey::Machine(t) => {
                let mut files = machine_model(t).map(|m| whole(m.file)).unwrap_or_default();
                files.extend(fittings(t, pos, d.yaw));
                (machine_parts(t), Some(d.id), models::height(t.into()), files)
            }
            ModelKey::Belt(tier, shape) => (Vec::new(), None, 0.0, whole(belt_model(tier, shape).file)),
            ModelKey::Line(kind, tier, links) => (Vec::new(), None, 0.0, line_models(kind, tier, links)),
        };
        // smaller over what stands on a desk
        let sign = if matches!(d.key, ModelKey::Machine(t) if building(t).small) { 0.18 } else { 0.5 };
        let still = Still { within: TOGETHER, forever: false, flat: matches!(d.key, ModelKey::Line(..)), indoors: room::indoors(pos + Vec3::Y) };
        let root = commands
            .spawn((Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(d.yaw)).with_scale(Vec3::splat(d.scale)), Visibility::default(), OnFloor(shop::room_at(pos))))
            .with_children(|p| {
                for f in &files {
                    p.spawn((WorldAssetRoot(models.get(f.file)), Transform::from_translation(f.pos).with_rotation(Quat::from_rotation_y(f.yaw)), still));
                }
                for (who, w) in workers.iter().enumerate() {
                    let at = Transform::from_translation(w.pos).with_rotation(Quat::from_rotation_y(w.yaw));
                    p.spawn((WorldAssetRoot(models.get(w.file)), at, Visibility::default(), Person::Worker { machine: d.id, who }));
                }
                spawn_parts(p, &kit, &pal, &parts, machine);
                if let Some(id) = machine {
                    p.spawn((
                        Mesh3d(kit.mesh(Shape::Sphere)),
                        MeshMaterial3d(pal.ink(Ink::Red)),
                        Transform::from_xyz(0.0, top + 1.4 * sign, 0.0).with_scale(Vec3::splat(sign)),
                        Visibility::Hidden,
                        AlertSign(id),
                    ));
                }
            })
            .id();
        match d.key {
            ModelKey::Machine(t) => {
                commands.entity(root).insert(Mover(d.id, t));
            }
            ModelKey::Belt(tier, _) => {
                commands.entity(root).insert(Belt { id: d.id, tier });
            }
            ModelKey::Line(..) => {}
        }
        spawned.entities.insert(d.id, (root, d.key, pos, d.yaw));
    }
}

fn sync_items(
    mut commands: Commands,
    game: Res<GameRes>,
    models: Res<Models>,
    mut spawned: ResMut<Spawned>,
    mut placed: Query<&mut Transform, With<ItemModel>>,
) {
    let views = scene::items(&game.0.sim, game.0.alpha());
    let live: HashMap<u32, &str> = views.iter().map(|v| (v.id, item_model(v.kind, v.look).file)).collect();
    spawned.items.retain(|id, (e, file)| {
        let keep = live.get(id) == Some(file);
        if !keep {
            commands.entity(*e).despawn();
        }
        keep
    });
    for v in views {
        let place = Transform::from_translation(v.pos).with_rotation(Quat::from_rotation_y(v.yaw)).with_scale(Vec3::splat(v.scale));
        if let Some(&(e, _)) = spawned.items.get(&v.id) {
            if let Ok(mut t) = placed.get_mut(e) {
                *t = place;
            }
            continue;
        }
        let file = item_model(v.kind, v.look).file;
        let mut root = commands.spawn((place, Visibility::default(), ItemModel, OnFloor(shop::room_at(v.pos)), WorldAssetRoot(models.get(file))));
        if let Some((_, carry)) = hired(v.kind) {
            root.insert(Person::Rider { item: v.id, carry });
        }
        let root = root.id();
        spawned.items.insert(v.id, (root, file));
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
            Some(Mood::Idle) => Ink::Yellow,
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

/// A see-through model of what is in hand (one for each piece of a run of belts); hidden until every
/// part of it is tinted.
#[derive(Component)]
struct Ghost;
#[derive(Component)]
struct Highlight;
/// Port markers and floor cells of the hologram or the aimed building; rebuilt when they change.
#[derive(Component)]
struct Marker;

/// What the markers and the ghost show now.
#[derive(Resource, Default)]
struct ShownTool {
    /// the models, placed in the world, and their ghosts
    ghosts: Vec<(Placed, Entity)>,
    ports: Vec<PortMark>,
    cells: Vec<(Vec3, bool)>,
    /// the ghost's colour: it can be built there
    ok: bool,
}

fn spawn_markers(mut commands: Commands, kit: Res<Kit>, pal: Res<Palette>) {
    commands.spawn((Mesh3d(kit.mesh(Shape::Cube)), MeshMaterial3d(pal.highlight.clone()), Transform::default(), Visibility::Hidden, Highlight));
    commands.insert_resource(ShownTool::default());
}

fn port_ink(kind: PortKind) -> Ink {
    match kind {
        PortKind::In => Ink::Paper,
        PortKind::Out | PortKind::Pass => Ink::Green,
        PortKind::Reject | PortKind::Bug => Ink::Red,
        PortKind::Power => Ink::Yellow,
        PortKind::Compute => Ink::Blue,
        PortKind::Filter => Ink::Screen,
        PortKind::Overflow => Ink::Orange,
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn draw_tool(
    mut commands: Commands,
    mut game: ResMut<GameRes>,
    params: Res<crate::ParamsRes>,
    kit: Res<Kit>,
    pal: Res<Palette>,
    models: Res<Models>,
    mut shown: ResMut<ShownTool>,
    markers: Query<Entity, With<Marker>>,
    mut ghosts: Query<&mut Transform, (With<Ghost>, Without<Highlight>)>,
    mut highlight: Single<(&mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>), (With<Highlight>, Without<Ghost>)>,
) {
    let recording = params.0.recording();
    let holo = scene::hologram(&mut game.0).filter(|_| !recording);
    let aimed = scene::highlight(&game.0).filter(|_| !recording);

    let (ht, hv, hm) = &mut *highlight;
    **hv = if aimed.is_some() { Visibility::Visible } else { Visibility::Hidden };
    if let Some(a) = &aimed {
        let tall = a.height + 0.1;
        **ht = Transform::from_translation(a.centre + Vec3::Y * tall / 2.0).with_scale(Vec3::new(a.width + 0.1, tall, a.width + 0.1));
        let want = if a.dismantle { &pal.ghost_bad } else { &pal.highlight };
        if hm.0 != *want {
            hm.0 = want.clone();
        }
    }

    // The ghosts: the models themselves, tinted by `tint_ghost`. One that shows the same model as
    // before only moves, so a run that grows doesn't flicker.
    let size = holo.as_ref().map_or(1.0, |h| h.scale);
    let files: Vec<Placed> = holo.as_ref().map(ghost_places).unwrap_or_default();
    let keep = files.len().min(shown.ghosts.len());
    for old in shown.ghosts.drain(keep..) {
        commands.entity(old.1).despawn();
    }
    for (i, f) in files.into_iter().enumerate() {
        let place = Transform::from_translation(f.pos).with_rotation(Quat::from_rotation_y(f.yaw)).with_scale(Vec3::splat(GHOST_SCALE * size));
        match shown.ghosts.get_mut(i) {
            Some((was, _)) if *was == f => {}
            Some((was, e)) if was.file == f.file => {
                if let Ok(mut t) = ghosts.get_mut(*e) {
                    *t = place;
                }
                *was = f;
            }
            old => {
                let e = commands.spawn((place, Visibility::Hidden, Ghost)).with_child(WorldAssetRoot(models.get(f.file))).id();
                match old {
                    Some(old) => {
                        commands.entity(old.1).despawn();
                        *old = (f, e);
                    }
                    None => shown.ghosts.push((f, e)),
                }
            }
        }
    }
    shown.ok = holo.as_ref().is_some_and(|h| h.ok);

    let holo_cell = holo.as_ref().map_or(0.0, |h| h.cell);
    let (ports, cells) = match (holo, aimed) {
        (Some(h), _) => (h.ports, h.cells),
        (None, Some(a)) => (a.ports, Vec::new()),
        _ => Default::default(),
    };
    if shown.ports == ports && shown.cells == cells {
        return;
    }
    for e in &markers {
        commands.entity(e).despawn();
    }
    let across = holo_cell * 0.94;
    for (pos, free) in &cells {
        let mat = if *free { &pal.ghost_ok } else { &pal.ghost_bad };
        commands.spawn((
            Mesh3d(kit.mesh(Shape::Cube)),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(*pos + Vec3::Y * 0.03).with_scale(Vec3::new(across, 0.04, across)),
            NotShadowCaster,
            Marker,
        ));
    }
    for m in &ports {
        let (shape, scale) = match m.kind {
            PortKind::Power | PortKind::Compute => (Shape::Cube, Vec3::new(0.35, 0.12, 0.35)),
            // width, length and thickness: the cone lies flat, an arrow on the floor
            _ => (Shape::Cone, Vec3::new(0.9, 1.1, 0.15)),
        };
        // Cones point out of the building for outputs and in for inputs.
        let flip = if m.kind == PortKind::In { std::f32::consts::PI } else { 0.0 };
        let rot = Quat::from_rotation_y(m.yaw + flip) * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        commands.spawn((
            Mesh3d(kit.mesh(shape)),
            MeshMaterial3d(pal.ink(port_ink(m.kind))),
            Transform::from_translation(m.pos).with_rotation(if shape == Shape::Cone { rot } else { Quat::IDENTITY }).with_scale(scale * m.scale),
            Marker,
        ));
    }
    shown.ports = ports;
    shown.cells = cells;
}

/// A little bigger than life, so the ghost doesn't flicker against what it overlaps.
const GHOST_SCALE: f32 = 1.005;

/// The hologram's models, placed in the world.
fn ghost_places(h: &scene::Hologram) -> Vec<Placed> {
    let turn = Quat::from_rotation_y(h.yaw);
    h.files.iter().map(|f| Placed { file: f.file, pos: h.centre + Vec3::Y * 0.02 + turn * f.pos, yaw: h.yaw + f.yaw }).collect()
}

/// Paint every part of the ghost's model green or red once it has spawned, then show it.
fn tint_ghost(
    mut commands: Commands,
    shown: Res<ShownTool>,
    pal: Res<Palette>,
    children: Query<&Children>,
    mut ghosts: Query<(Entity, &mut Visibility), With<Ghost>>,
    mut parts: Query<&mut MeshMaterial3d<StandardMaterial>>,
) {
    let want = if shown.ok { &pal.ghost_ok } else { &pal.ghost_bad };
    for (ghost, mut vis) in &mut ghosts {
        let mut any = false;
        for e in children.iter_descendants(ghost) {
            let Ok(mut mat) = parts.get_mut(e) else { continue };
            any = true;
            if mat.0 != *want {
                mat.0 = want.clone();
                commands.entity(e).insert(NotShadowCaster);
            }
        }
        if any && *vis != Visibility::Visible {
            *vis = Visibility::Visible;
        }
    }
}
