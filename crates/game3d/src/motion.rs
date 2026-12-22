//! Moves what `autonation_client::motion` says moves: it asks for the pose of every moving part of the
//! models each frame, scrolls the belts and draws the smoke. How anything moves is decided there.

use std::collections::HashMap;
use std::f32::consts::TAU;

use autonation_client::motion::{self, Fume, Motion, Move, belt_held};
use autonation_client::scene::ItemDrawn;
use autonation_sim::{ItemKind, MachineType};
use bevy::asset::RenderAssetUsages;
use bevy::gltf::GltfMaterialName;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::math::Affine2;
use bevy::mesh::Indices;
use bevy::prelude::*;
use bevy::render::render_resource::PrimitiveTopology;

use crate::world::{DrawSet, EntitySync};
use crate::{GameRes, MainCamera};

pub struct MotionPlugin;

impl Plugin for MotionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MotionRes>()
            .init_resource::<Belts>()
            .add_systems(Startup, setup_fumes)
            .add_systems(Update, (advance, find_parts, find_belts, pose_parts, run_belts, draw_fumes).chain().in_set(DrawSet).after(EntitySync));
    }
}

#[derive(Resource, Default)]
struct MotionRes(Motion);

/// On the root of a model that has moving parts: whose they are.
#[derive(Component, Clone, Copy)]
pub enum Mover {
    Machine(u32, MachineType),
    Rider { item: u32, kind: ItemKind, riding: bool },
}

impl Mover {
    pub fn rider(v: &ItemDrawn) -> Mover {
        Mover::Rider { item: v.id, kind: v.kind, riding: v.moving }
    }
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
        let Some((root, mover)) = parents.iter_ancestors(e).find_map(|a| Some((a, *movers.get(a).ok()?))) else { continue };
        let of = |rig: &[motion::Joint]| rig.iter().find(|j| j.node == name.as_str()).map(|j| j.moves);
        let moves = match mover {
            Mover::Machine(_, ty) => of(&motion::rig(ty)),
            Mover::Rider { kind, .. } => of(motion::rider_rig(kind)),
        };
        if let Some(moves) = moves {
            commands.entity(e).insert(MovingPart { root, moves, rest: *rest });
        }
    }
}

fn pose_parts(motion: Res<MotionRes>, movers: Query<&Mover>, mut parts: Query<(&MovingPart, &mut Transform, &mut Visibility)>) {
    for (part, mut t, mut vis) in &mut parts {
        let pose = match movers.get(part.root) {
            Ok(Mover::Machine(id, _)) => motion.0.pose(*id, part.moves),
            Ok(Mover::Rider { item, riding, .. }) => motion.0.rider_pose(*item, *riding, part.moves),
            Err(_) => continue,
        };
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

/// A soft, uneven blob one metre wide, facing +Z: its shape is in the opacity of its corners.
fn puff_mesh() -> Mesh {
    const RINGS: u32 = 10;
    const SPOKES: u32 = 32;
    let mut pos = Vec::new();
    let mut color = Vec::new();
    let mut index = Vec::new();
    for ring in 0..=RINGS {
        for spoke in 0..SPOKES {
            let out = ring as f32 / RINGS as f32;
            let a = spoke as f32 / SPOKES as f32 * TAU;
            // the rim comes and goes, and the inside is mottled
            let rim = 0.42 + 0.04 * (a * 3.0 + 1.0).sin() + 0.03 * (a * 5.0 + 4.0).sin() + 0.02 * (a * 9.0).sin();
            let p = Vec2::from_angle(a) * out * rim;
            // thick in the middle, soft at the rim
            let edge = (1.35 * (1.0 - out)).min(1.0);
            let mottle = 0.82 + 0.18 * (p.x * 15.0 + 1.0).sin() * (p.y * 13.0).cos();
            pos.push([p.x, p.y, 0.0]);
            color.push([1.0, 1.0, 1.0, edge * edge * (3.0 - 2.0 * edge) * mottle]);
            if ring < RINGS {
                let (here, next) = (ring * SPOKES + spoke, ring * SPOKES + (spoke + 1) % SPOKES);
                index.extend([here, here + SPOKES, next + SPOKES, here, next + SPOKES, next]);
            }
        }
    }
    let n = pos.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, color)
        .with_inserted_indices(Indices::U32(index))
}

fn setup_fumes(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut shades = HashMap::new();
    for (fume, colour, most) in [(Fume::Smoke, Color::srgb(0.19, 0.18, 0.175), 0.75), (Fume::Steam, Color::srgb(0.95, 0.96, 0.97), 0.45)] {
        let steps = (1..=STEPS)
            .map(|k| {
                materials.add(StandardMaterial {
                    base_color: colour.with_alpha(most * k as f32 / STEPS as f32),
                    alpha_mode: AlphaMode::Blend,
                    perceptual_roughness: 1.0,
                    reflectance: 0.0,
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
                let e = commands.spawn((blob, MeshMaterial3d(material), place, Visibility::Inherited, NotShadowCaster, NotShadowReceiver, PuffSprite)).id();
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
