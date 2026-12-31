//! Moves what `autonation_client::motion` says moves: it asks for the pose of every moving part of the
//! models each frame, scrolls the belts and draws the smoke. How anything moves is decided there.

use std::collections::HashMap;
use std::f32::consts::TAU;

use autonation_client::cinema;
use autonation_client::crowd::Who;
use autonation_client::faces::Face;
use autonation_client::motion::{self, Fume, Motion, Move, belt_held};
use autonation_client::people::{self, Figure, Worker};
use autonation_client::{errands, row, talk};
use autonation_sim::MachineType;
use bevy::asset::RenderAssetUsages;
use bevy::gltf::GltfMaterialName;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::math::Affine2;
use bevy::mesh::Indices;
use bevy::mesh::morph::MorphWeights;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat};

use crate::room::OnFloor;
use crate::world::{DrawSet, EntitySync, ModelSet, Models};
use crate::{GameRes, MainCamera};

pub struct MotionPlugin;

impl Plugin for MotionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MotionRes>()
            .init_resource::<Belts>()
            .add_systems(Startup, (setup_fumes, spawn_founder.after(ModelSet)))
            .add_systems(Update, (advance, find_parts, find_bones, find_belts, pose_parts, pose_people, run_belts, draw_fumes).chain().in_set(DrawSet).after(EntitySync));
    }
}

#[derive(Resource, Default)]
pub struct MotionRes(pub Motion);

/// On the root of a machine: whose moving parts are under it.
#[derive(Component, Clone, Copy)]
pub struct Mover(pub u32, pub MachineType);

/// On the root of a person's model: who it is.
#[derive(Component, Clone, Copy)]
pub enum Person {
    /// one of the people who work at a machine
    Worker { machine: u32, who: Worker },
    /// the founder in the opening: otherwise that is the player
    Founder,
    /// somebody on Runway Row
    Passer(usize),
    /// the first one we hire, on the way from Hire & Sons
    Newcomer,
}

/// How somebody stands now (nothing: they are not there).
#[derive(Component, Default)]
struct Posed(Option<(Figure, Face)>);

/// A joint of a person's skeleton.
#[derive(Component)]
struct Bone {
    person: Entity,
    joint: usize,
}

/// The part of a person's model that blinks and talks.
#[derive(Component)]
struct Features {
    person: Entity,
}

/// What a person carries, shown when it is in their hands.
#[derive(Component)]
struct Carried {
    person: Entity,
    /// its node in the model
    thing: String,
}

/// On the root of a belt cell.
#[derive(Component, Clone, Copy)]
pub struct Belt {
    pub id: u32,
    pub tier: usize,
}

/// A node of a model that moves: the model it is in, how it moves and where it was made.
#[derive(Component)]
struct MovingPart {
    root: Entity,
    moves: Move,
    rest: Transform,
}

/// The running surface of a belt.
#[derive(Component)]
struct Surface(Belt);

fn advance(mut game: ResMut<GameRes>, mut motion: ResMut<MotionRes>) {
    let alpha = game.0.alpha();
    motion.0.update(&mut game.0.sim, alpha);
}

/// The moving nodes of models that have just appeared (their names start with "move_").
fn find_parts(mut commands: Commands, added: Query<(Entity, &Name, &Transform), Added<Name>>, parents: Query<&ChildOf>, movers: Query<&Mover>) {
    for (e, name, rest) in &added {
        if !name.starts_with("move_") {
            continue;
        }
        let Some((root, &Mover(_, ty))) = parents.iter_ancestors(e).find_map(|a| Some((a, movers.get(a).ok()?))) else { continue };
        if let Some(j) = motion::rig(ty).iter().find(|j| j.node == name.as_str()) {
            commands.entity(e).insert(MovingPart { root, moves: j.moves, rest: *rest });
        }
    }
}

fn pose_parts(motion: Res<MotionRes>, movers: Query<&Mover>, mut parts: Query<(&MovingPart, &mut Transform, &mut Visibility)>) {
    for (part, mut t, mut vis) in &mut parts {
        let Ok(&Mover(id, _)) = movers.get(part.root) else { continue };
        let pose = motion.0.pose(id, part.moves);
        let want = if pose.shown { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
        if !pose.shown {
            continue;
        }
        let rest = &part.rest;
        let place = Transform {
            translation: rest.translation + rest.rotation * pose.shift,
            rotation: rest.rotation * pose.turn,
            scale: rest.scale * pose.scale,
        };
        if *t != place {
            *t = place;
        }
    }
}

fn spawn_founder(mut commands: Commands, models: Res<Models>) {
    let (pos, yaw) = cinema::FOUNDER_AT;
    let place = Transform::from_translation(cinema::in_office(pos)).with_rotation(Quat::from_rotation_y(cinema::OFFICE_AT.1 + yaw));
    commands.spawn((WorldAssetRoot(models.get(people::FOUNDER)), place, Visibility::Hidden, Person::Founder));
}

/// The bones of people who have just appeared, and what they carry.
fn find_bones(
    mut commands: Commands,
    came: Query<Entity, Added<Person>>,
    added: Query<(Entity, &Name), Added<Name>>,
    faces: Query<Entity, Added<MorphWeights>>,
    parents: Query<&ChildOf>,
    people: Query<(), With<Person>>,
) {
    for e in &came {
        commands.entity(e).insert(Posed::default());
    }
    for e in &faces {
        if let Some(person) = parents.iter_ancestors(e).find(|&a| people.contains(a)) {
            commands.entity(e).insert(Features { person });
        }
    }
    for (e, name) in &added {
        let bone = name.strip_prefix("bone_");
        // under what is carried are its pieces, one a material ("carry_mug.steel"): they show when it does
        if bone.is_none() && (!name.starts_with("carry_") || name.contains('.')) {
            continue;
        }
        let Some(person) = parents.iter_ancestors(e).find(|&a| people.contains(a)) else { continue };
        match bone {
            Some(bone) => {
                if let Some(joint) = people::SKELETON.iter().position(|b| b.name == bone) {
                    commands.entity(e).insert(Bone { person, joint });
                }
            }
            None => {
                commands.entity(e).insert(Carried { person, thing: name.to_string() });
            }
        }
    }
}

#[allow(clippy::type_complexity)]
fn pose_people(
    game: Res<GameRes>,
    camera: Single<&GlobalTransform, With<MainCamera>>,
    motion: Res<MotionRes>,
    mut people: Query<(&Person, &mut Posed, &mut Transform, &mut Visibility), (Without<Bone>, Without<Carried>)>,
    mut bones: Query<(&Bone, &mut Transform), Without<Person>>,
    mut things: Query<(&Carried, &mut Visibility), Without<Person>>,
    mut faces: Query<(&Features, &mut MorphWeights)>,
) {
    let row_in_sight = row::in_sight(camera.translation());
    let deeds = game.0.deeds();
    for (person, mut posed, mut place, mut vis) in &mut people {
        posed.0 = match *person {
            Person::Worker { machine, who } => motion.0.worker(machine, &who).filter(|_| !errands::on_the_way(&game.0, machine)).map(|f| (f.on(who.file), motion.0.worker_face(machine, &who))),
            Person::Founder => cinema::founder(&game.0).map(|f| (f.on(people::FOUNDER), Face::default())),
            Person::Passer(i) => game.0.crowd.passer(i, motion.0.now(), deeds).filter(|_| row_in_sight).and_then(|p| {
                *place = Transform::from_translation(p.pos).with_rotation(Quat::from_rotation_y(p.yaw));
                p.figure.map(|f| (f.on(row::person_file(i)), talk::face(&game.0, Who::Passer(i))))
            }),
            Person::Newcomer => errands::newcomer(&game.0).and_then(|p| {
                *place = Transform::from_translation(p.pos).with_rotation(Quat::from_rotation_y(p.yaw));
                p.figure.map(|f| (f.on(errands::newcomer_file()), errands::newcomer_face(&game.0)))
            }),
        };
        vis.set_if_neq(if posed.0.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    }
    let figure = |e: Entity| people.get(e).ok().and_then(|(_, posed, ..)| posed.0.as_ref());
    for (features, mut weights) in &mut faces {
        let Some((_, face)) = figure(features.person) else { continue };
        // only when something moved: the weights go to the graphics card again
        if weights.weights() != face {
            weights.weights_mut().copy_from_slice(face);
        }
    }
    for (bone, mut t) in &mut bones {
        let Some((f, _)) = figure(bone.person) else { continue };
        t.rotation = f.turns[bone.joint];
        // everything hangs from the hips; the other joints only turn
        if bone.joint == 0 {
            t.translation = f.hips;
        }
    }
    for (thing, mut vis) in &mut things {
        let Some((f, _)) = figure(thing.person) else { continue };
        vis.set_if_neq(if f.carrying.node() == Some(thing.thing.as_str()) { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// The belt surface as the models have it, once per tier for the belts that run and once for those that
/// stand still.
#[derive(Resource, Default)]
struct Belts {
    running: Vec<Handle<StandardMaterial>>,
    still: Handle<StandardMaterial>,
}

const TIERS: usize = 3;

fn find_belts(
    mut commands: Commands,
    added: Query<(Entity, &GltfMaterialName, &MeshMaterial3d<StandardMaterial>), Added<GltfMaterialName>>,
    parents: Query<&ChildOf>,
    belts: Query<&Belt>,
    mut shared: ResMut<Belts>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (e, name, material) in &added {
        if name.0 != "belt" {
            continue;
        }
        let Some(belt) = parents.iter_ancestors(e).find_map(|a| belts.get(a).ok()) else { continue };
        if shared.running.is_empty() {
            let Some(made) = materials.get(&material.0).cloned() else { continue };
            shared.running = (0..TIERS).map(|_| materials.add(made.clone())).collect();
            shared.still = materials.add(made);
        }
        commands.entity(e).insert(Surface(*belt));
    }
}

fn run_belts(
    game: Res<GameRes>,
    motion: Res<MotionRes>,
    shared: Res<Belts>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut surfaces: Query<(&Surface, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    for (tier, h) in shared.running.iter().enumerate() {
        let run = motion.0.belt_run(tier);
        // only when it moved: a changed material is sent to the graphics card again
        if materials.get(h).is_some_and(|m| m.uv_transform.translation.y != run)
            && let Some(mut m) = materials.get_mut(h)
        {
            m.uv_transform = Affine2::from_translation(Vec2::new(0.0, run));
        }
    }
    let state = game.0.sim.state();
    for (Surface(belt), mut material) in &mut surfaces {
        let held = state.entities.get(&belt.id).is_some_and(belt_held);
        let want = if held { &shared.still } else { &shared.running[belt.tier.min(TIERS - 1)] };
        if material.0 != *want {
            material.0 = want.clone();
        }
    }
}

/// Puffs of smoke and steam: soft blobs that face the camera, from thin to thick.
#[derive(Resource)]
struct Fumes {
    blob: Handle<Mesh>,
    materials: HashMap<Fume, Vec<Handle<StandardMaterial>>>,
    /// drawn puffs, used again every frame
    pool: Vec<Entity>,
}

/// Steps of thickness: puffs of one step share a material.
const STEPS: usize = 12;

#[derive(Component)]
struct PuffSprite;

/// A round, bulging card half a metre in radius, facing +Z. Its normals lean outwards, so the light
/// gives a puff a lit side and a dark one, like a ball.
fn puff_mesh() -> Mesh {
    const SPOKES: u32 = 16;
    let mut pos = vec![[0.0, 0.0, 0.0]];
    let mut normal = vec![[0.0, 0.0, 1.0]];
    let mut uv = vec![[0.5, 0.5]];
    let mut index = Vec::new();
    for (ring, out) in [0.5, 1.0].into_iter().enumerate() {
        for spoke in 0..SPOKES {
            let p = Vec2::from_angle(spoke as f32 / SPOKES as f32 * TAU) * out;
            pos.push([p.x * 0.5, p.y * 0.5, 0.0]);
            normal.push(Vec3::new(p.x * 1.3, p.y * 1.3, 1.0).normalize().to_array());
            uv.push([p.x * 0.5 + 0.5, p.y * 0.5 + 0.5]);
            let (here, next) = (1 + ring as u32 * SPOKES + spoke, 1 + ring as u32 * SPOKES + (spoke + 1) % SPOKES);
            if ring == 0 {
                index.extend([0, here, next]);
            } else {
                index.extend([here - SPOKES, here, next, here - SPOKES, next, next - SPOKES]);
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normal)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(index))
}

/// A picture of one puff: billows of a few sizes in its opacity, thinning out to nothing at the rim.
fn puff_picture() -> Image {
    const SIZE: usize = 128;
    // smooth noise: random numbers on a grid, blended in between
    let hash = |x: i32, y: i32| {
        let h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
        let h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
        ((h ^ (h >> 13)) & 0xFFFF) as f32 / 65535.0
    };
    let noise = |x: f32, y: f32| {
        let (i, j) = (x.floor() as i32, y.floor() as i32);
        let s = |t: f32| t * t * (3.0 - 2.0 * t);
        let (u, v) = (s(x.fract()), s(y.fract()));
        let row = |j: i32| hash(i, j) + (hash(i + 1, j) - hash(i, j)) * u;
        row(j) + (row(j + 1) - row(j)) * v
    };
    let mut data = Vec::with_capacity(SIZE * SIZE * 4);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) / SIZE as f32;
            let billows: f32 = (0..4).map(|o| noise(p.x * 5.0 * (1 << o) as f32, p.y * 5.0 * (1 << o) as f32) / (2 << o) as f32).sum();
            let out = (p - 0.5).length() * 2.0;
            // the noise eats into the rim, so no puff is round
            let a = ((1.0 - out) * 1.7 + (billows - 0.5) * 1.5).clamp(0.0, 1.0) * ((1.0 - out) * 5.0).clamp(0.0, 1.0);
            data.extend([255, 255, 255, (a * a * (3.0 - 2.0 * a) * 255.0) as u8]);
        }
    }
    Image::new(
        Extent3d { width: SIZE as u32, height: SIZE as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

fn setup_fumes(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let picture = images.add(puff_picture());
    let mut shades = HashMap::new();
    for (fume, colour, most) in [(Fume::Smoke, Color::srgb(0.40, 0.39, 0.38), 0.5), (Fume::Steam, Color::srgb(0.95, 0.96, 0.97), 0.45)] {
        let steps = (1..=STEPS)
            .map(|k| {
                materials.add(StandardMaterial {
                    base_color: colour.with_alpha(most * k as f32 / STEPS as f32),
                    base_color_texture: Some(picture.clone()),
                    alpha_mode: AlphaMode::Blend,
                    perceptual_roughness: 1.0,
                    reflectance: 0.0,
                    // light comes through it
                    diffuse_transmission: 0.4,
                    ..default()
                })
            })
            .collect();
        shades.insert(fume, steps);
    }
    commands.insert_resource(Fumes { blob: meshes.add(puff_mesh()), materials: shades, pool: Vec::new() });
}

fn draw_fumes(
    mut commands: Commands,
    game: Res<GameRes>,
    motion: Res<MotionRes>,
    mut fumes: ResMut<Fumes>,
    camera: Single<&Transform, (With<MainCamera>, Without<PuffSprite>)>,
    mut sprites: Query<(&mut Transform, &mut MeshMaterial3d<StandardMaterial>, &mut Visibility), With<PuffSprite>>,
) {
    let mut used = 0;
    for p in motion.0.puffs(&game.0.sim) {
        let step = (p.thick * STEPS as f32).ceil() as usize;
        if step == 0 {
            continue;
        }
        let material = fumes.materials[&p.fume][step.min(STEPS) - 1].clone();
        let place = Transform {
            translation: p.pos,
            rotation: camera.rotation * Quat::from_rotation_z(p.turn % TAU),
            scale: Vec3::splat(p.size),
        };
        match fumes.pool.get(used).and_then(|&e| sprites.get_mut(e).ok()) {
            Some((mut t, mut m, mut vis)) => {
                *t = place;
                if m.0 != material {
                    m.0 = material;
                }
                vis.set_if_neq(Visibility::Inherited);
            }
            None => {
                let blob = Mesh3d(fumes.blob.clone());
                let e = commands.spawn((blob, MeshMaterial3d(material), place, Visibility::Inherited, NotShadowCaster, NotShadowReceiver, PuffSprite, OnFloor(None))).id();
                fumes.pool.push(e);
            }
        }
        used += 1;
    }
    for &e in fumes.pool.iter().skip(used) {
        if let Ok((_, _, mut vis)) = sprites.get_mut(e) {
            vis.set_if_neq(Visibility::Hidden);
        }
    }
}
