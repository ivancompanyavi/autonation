//! Mirrors the sim into the scene: one model per building, one cube per item on a belt.
//! Models are simple shapes built in code (Ivan's pick, 2026-12-18).

use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;
use spike_sim::config::{CELL_METRES, def};
use spike_sim::inspect::mood;
use spike_sim::{Dir, Entity as SimEntity, ItemKind, Kind, Mood};

use crate::look::{Ink, Palette, part};
use crate::{Frozen, SimRes};

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Spawned>()
            .add_systems(Startup, setup_kit)
            .add_systems(Update, (sync_buildings, sync_items, sync_moods).chain());
    }
}

#[derive(Resource)]
pub struct Kit {
    cube: Handle<Mesh>,
    sphere: Handle<Mesh>,
    cylinder: Handle<Mesh>,
    cone: Handle<Mesh>,
    capsule: Handle<Mesh>,
    torus: Handle<Mesh>,
    pub item: Handle<Mesh>,
}

fn setup_kit(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(Kit {
        cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        sphere: meshes.add(Sphere::new(0.5)),
        cylinder: meshes.add(Cylinder::new(0.5, 1.0)),
        cone: meshes.add(Cone { radius: 0.5, height: 1.0 }),
        capsule: meshes.add(Capsule3d::new(0.5, 1.0)),
        torus: meshes.add(Torus::new(0.4, 0.5)),
        item: meshes.add(Cuboid::new(0.55, 0.55, 0.55)),
    });
}

#[derive(Resource, Default)]
pub struct Spawned {
    buildings: HashMap<u32, (Entity, Dir)>,
    items: HashMap<u32, Entity>,
}

/// Root of a building's model; holds the sim id.
#[derive(Component)]
pub struct BuildingModel;

/// A part that changes colour with the machine's mood (the robot's head).
#[derive(Component)]
pub struct MoodHead(pub u32);

pub fn yaw(dir: Dir) -> Quat {
    Quat::from_rotation_y(-(dir.quarter_turns() as f32) * FRAC_PI_2)
}

/// World position of a footprint's centre at ground level.
pub fn footprint_centre(x: i32, z: i32, size: i32) -> Vec3 {
    let half = size as f32 / 2.0;
    Vec3::new((x as f32 + half) * CELL_METRES, 0.0, (z as f32 + half) * CELL_METRES)
}

fn sync_buildings(mut commands: Commands, sim: Res<SimRes>, kit: Res<Kit>, palette: Res<Palette>, mut spawned: ResMut<Spawned>) {
    let entities = &sim.0.state().entities;
    let alive: HashMap<u32, &SimEntity> = entities.iter().map(|e| (e.id, e)).collect();
    spawned.buildings.retain(|id, (entity, dir)| match alive.get(id) {
        Some(e) if e.dir == *dir => true,
        _ => {
            commands.entity(*entity).despawn();
            false
        }
    });
    for e in entities {
        if spawned.buildings.contains_key(&e.id) {
            continue;
        }
        let root = spawn_model(&mut commands, &kit, &palette, e);
        spawned.buildings.insert(e.id, (root, e.dir));
    }
}

pub fn spawn_model(commands: &mut Commands, kit: &Kit, palette: &Palette, e: &SimEntity) -> Entity {
    let size = def(e.kind).size;
    let t = Transform::from_translation(footprint_centre(e.x, e.z, size)).with_rotation(yaw(e.dir));
    let id = e.id;
    let kind = e.kind;
    commands
        .spawn((t, Visibility::default(), BuildingModel))
        .with_children(|p| build_parts(p, kit, palette, kind, id))
        .id()
}

fn at(x: f32, y: f32, z: f32, sx: f32, sy: f32, sz: f32) -> Transform {
    Transform::from_xyz(x, y, z).with_scale(Vec3::new(sx, sy, sz))
}

/// Model parts in local space: centre of the footprint at the origin, front = -Z.
/// For 2x2 buildings the output port is at the front-left cell (x = -1), the reject
/// port on the right side at the front (z = -1), matching the sim's `side_cell`.
pub fn build_parts(p: &mut ChildSpawnerCommands, kit: &Kit, pal: &Palette, kind: Kind, id: u32) {
    const O: f32 = 0.06; // outline thickness as a share of size
    match kind {
        Kind::Belt => {
            part(p, pal, &kit.cube, Ink::Dark, at(0.0, 0.12, 0.0, 1.9, 0.24, 1.9), 0.03);
            part(p, pal, &kit.cube, Ink::Grey, at(-0.85, 0.3, 0.0, 0.18, 0.18, 1.9), 0.0);
            part(p, pal, &kit.cube, Ink::Grey, at(0.85, 0.3, 0.0, 0.18, 0.18, 1.9), 0.0);
            let arrow = Transform::from_xyz(0.0, 0.26, -0.2)
                .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
                .with_scale(Vec3::new(0.7, 0.6, 0.05));
            part(p, pal, &kit.cone, Ink::Yellow, arrow, 0.0);
        }
        Kind::DataMine => {
            part(p, pal, &kit.cube, Ink::Grey, at(0.0, 0.2, 0.0, 3.6, 0.4, 3.6), O);
            part(p, pal, &kit.cube, Ink::Blue, at(0.0, 1.6, 0.4, 2.6, 2.4, 2.4), O);
            part(p, pal, &kit.cube, Ink::Paper, at(0.0, 1.9, -0.82, 1.8, 0.25, 0.05), 0.0);
            part(p, pal, &kit.cube, Ink::Paper, at(0.0, 1.4, -0.82, 1.8, 0.25, 0.05), 0.0);
            part(p, pal, &kit.cylinder, Ink::Dark, at(0.7, 3.3, 0.6, 0.12, 0.9, 0.12), 0.0);
            part(p, pal, &kit.sphere, Ink::Yellow, at(0.7, 3.8, 0.6, 0.45, 0.45, 0.45), O * 2.0);
            part(p, pal, &kit.cube, Ink::Dark, at(-1.0, 0.45, -1.6, 0.9, 0.5, 0.8), O);
        }
        Kind::Coder | Kind::Reviewer => {
            let body = if kind == Kind::Coder { Ink::Yellow } else { Ink::Blue };
            // Desk with the monitor turned towards the agent.
            part(p, pal, &kit.cube, Ink::Cardboard, at(0.0, 0.45, -0.7, 3.2, 0.9, 1.3), O);
            part(p, pal, &kit.cube, Ink::Dark, at(0.0, 1.45, -0.95, 1.5, 0.95, 0.12), O);
            part(p, pal, &kit.cube, Ink::Screen, at(0.0, 1.45, -0.88, 1.3, 0.78, 0.03), 0.0);
            // The agent: body, head (coloured by mood), eyes looking out over the desk.
            part(p, pal, &kit.capsule, body, at(0.0, 1.2, 0.8, 1.0, 0.75, 1.0), O);
            let head = part(p, pal, &kit.sphere, Ink::Skin, at(0.0, 2.3, 0.8, 1.1, 1.0, 1.1), O);
            p.commands().entity(head).insert(MoodHead(id));
            part(p, pal, &kit.sphere, Ink::Dark, at(-0.2, 2.4, 0.28, 0.16, 0.2, 0.16), 0.0);
            part(p, pal, &kit.sphere, Ink::Dark, at(0.2, 2.4, 0.28, 0.16, 0.2, 0.16), 0.0);
            part(p, pal, &kit.cylinder, Ink::Dark, at(0.0, 2.95, 0.8, 0.06, 0.4, 0.06), 0.0);
            part(p, pal, &kit.sphere, Ink::Red, at(0.0, 3.2, 0.8, 0.2, 0.2, 0.2), 0.0);
            // Output chute, front-left.
            part(p, pal, &kit.cube, Ink::Dark, at(-1.0, 0.3, -1.7, 0.9, 0.4, 0.6), O);
            if kind == Kind::Reviewer {
                // Magnifying glass and the red reject chute on the right.
                let lens = Transform::from_xyz(0.85, 1.75, 0.35)
                    .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                    .with_scale(Vec3::splat(0.8));
                part(p, pal, &kit.torus, Ink::Dark, lens, 0.0);
                part(p, pal, &kit.cylinder, Ink::Cardboard, at(0.85, 1.2, 0.45, 0.1, 0.7, 0.1), 0.0);
                part(p, pal, &kit.cube, Ink::Red, at(1.7, 0.3, -1.0, 0.6, 0.4, 0.9), O);
            }
        }
        Kind::ShipIt => {
            part(p, pal, &kit.cylinder, Ink::Grey, at(0.0, 0.15, 0.0, 3.6, 0.3, 3.6), O * 0.5);
            part(p, pal, &kit.cylinder, Ink::Paper, at(0.0, 1.5, 0.0, 1.2, 2.4, 1.2), O);
            part(p, pal, &kit.cone, Ink::Red, at(0.0, 3.2, 0.0, 1.2, 1.0, 1.2), O);
            part(p, pal, &kit.cylinder, Ink::Blue, at(0.0, 2.0, -0.58, 0.45, 0.05, 0.45).with_rotation(Quat::from_rotation_x(FRAC_PI_2)), 0.0);
            for i in 0..3 {
                let a = i as f32 * std::f32::consts::TAU / 3.0;
                let fin = Transform::from_xyz(a.sin() * 0.7, 0.75, a.cos() * 0.7)
                    .with_rotation(Quat::from_rotation_y(a))
                    .with_scale(Vec3::new(0.1, 0.9, 0.7));
                part(p, pal, &kit.cube, Ink::Red, fin, O);
            }
            part(p, pal, &kit.cube, Ink::Yellow, at(-1.0, 0.45, 1.3, 1.2, 0.6, 0.1), 0.0);
        }
        Kind::Trash => {
            part(p, pal, &kit.cylinder, Ink::Grey, at(0.0, 0.6, 0.0, 1.4, 1.2, 1.4), O);
            part(p, pal, &kit.cylinder, Ink::Dark, at(0.0, 1.25, 0.0, 1.55, 0.12, 1.55), O);
            part(p, pal, &kit.cube, Ink::Dark, at(0.0, 1.38, 0.0, 0.4, 0.12, 0.12), 0.0);
        }
    }
}

#[derive(Component)]
struct ItemModel;

fn sync_items(
    mut commands: Commands,
    sim: Res<SimRes>,
    kit: Res<Kit>,
    palette: Res<Palette>,
    fixed: Res<Time<Fixed>>,
    frozen: Res<Frozen>,
    mut spawned: ResMut<Spawned>,
    mut transforms: Query<&mut Transform, With<ItemModel>>,
) {
    let alpha = if frozen.0 { 0.0 } else { fixed.overstep_fraction() };
    let views = sim.0.items(alpha);
    let live: HashMap<u32, ()> = views.iter().map(|v| (v.id, ())).collect();
    spawned.items.retain(|id, e| {
        let keep = live.contains_key(id);
        if !keep {
            commands.entity(*e).despawn();
        }
        keep
    });
    for v in views {
        let pos = Vec3::new(v.x * CELL_METRES, 0.6, v.z * CELL_METRES);
        if let Some(&e) = spawned.items.get(&v.id) {
            if let Ok(mut t) = transforms.get_mut(e) {
                t.translation = pos;
            }
            continue;
        }
        let ink = match (v.kind, v.looks_defective) {
            (_, true) => Ink::Red,
            (ItemKind::Data, _) => Ink::Blue,
            (ItemKind::Code, _) => Ink::Green,
        };
        let root = commands
            .spawn((Transform::from_translation(pos), Visibility::default(), ItemModel))
            .with_children(|p| {
                part(p, &palette, &kit.item, ink, Transform::IDENTITY, 0.12);
            })
            .id();
        spawned.items.insert(v.id, root);
    }
}

fn sync_moods(
    sim: Res<SimRes>,
    palette: Res<Palette>,
    mut heads: Query<(&MoodHead, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    for (head, mut mat) in &mut heads {
        let Some(e) = sim.0.state().entities.iter().find(|e| e.id == head.0) else { continue };
        let ink = match mood(e) {
            Mood::Working => Ink::Skin,
            Mood::Idle => Ink::Grey,
            Mood::Blocked => Ink::Red,
        };
        let want = palette.ink(ink);
        if mat.0 != want {
            mat.0 = want;
        }
    }
}
