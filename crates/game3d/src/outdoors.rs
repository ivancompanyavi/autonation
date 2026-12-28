//! Draws what `autonation_client::surroundings` lays out round the campus: the town, its trees and traffic,
//! the grass on the lawns, and the clouds. Looks only: nothing here can be walked into or built on.

use std::f32::consts::TAU;

use autonation_client::room;
use autonation_client::surroundings::{self, Detail};
use autonation_sim::config::TICKS_PER_SECOND;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

use crate::look::WEB;
use crate::still::Still;
use crate::world::{ModelSet, Models};
use crate::{GameRes, MainCamera};

/// As far as anything is drawn (metres): the hills are nearer, the clouds are painted just before it.
pub const HORIZON: f32 = 4000.0;

/// Blades of grass: the first to go when the picture has to be drawn faster.
#[derive(Component)]
pub struct Grass;

pub struct OutdoorsPlugin;

impl Plugin for OutdoorsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (spawn_scenery, spawn_lawn, spawn_clouds, spawn_traffic).after(ModelSet))
            .add_systems(Update, drive)
            .add_systems(PostUpdate, carry_the_sky.before(TransformSystems::Propagate))
            .add_observer(show_within_range);
    }
}

/// A model that shows only between two distances: handed on to its meshes once it has loaded.
#[derive(Component)]
struct Within(VisibilityRange);

/// Pieces of the town this near each other (metres) are drawn as one.
const TOGETHER: f32 = 128.0;

/// Metres over which a near version of something fades into the far one.
const FADE: f32 = 6.0;

fn within(from: f32, to: f32) -> VisibilityRange {
    let start = if from > 0.0 { from..from + FADE } else { 0.0..0.0 };
    VisibilityRange { start_margin: start, end_margin: to..to + FADE, use_aabb: false }
}

fn spawn_scenery(mut commands: Commands, models: Res<Models>) {
    for s in surroundings::scenery().iter().filter(|s| !WEB || s.detail == Detail::All) {
        let place = Transform::from_translation(s.model.pos).with_rotation(Quat::from_rotation_y(s.model.yaw)).with_scale(Vec3::splat(s.size));
        let mut e = commands.spawn((WorldAssetRoot(models.get(s.model.file)), place));
        // WebGL 2 can't fade things by distance (its shaders don't even compile): there the far version of
        // a thing, the only one it has, always shows
        if !WEB && (s.from > 0.0 || s.to.is_finite()) {
            e.insert(Within(within(s.from, s.to)));
        } else {
            e.insert(Still { within: TOGETHER, forever: true, flat: false, indoors: false });
        }
    }
}

fn show_within_range(ready: On<WorldInstanceReady>, mut commands: Commands, ranges: Query<&Within>, children: Query<&Children>, meshes: Query<(), With<Mesh3d>>) {
    let Ok(range) = ranges.get(ready.entity) else { return };
    for e in children.iter_descendants(ready.entity).filter(|&e| meshes.contains(e)) {
        commands.entity(e).insert(range.0.clone());
    }
}

/// Blades of grass round the player. A browser has the lawn's picture only.
fn spawn_lawn(mut commands: Commands, server: Res<AssetServer>, mut materials: ResMut<Assets<StandardMaterial>>) {
    if WEB {
        return;
    }
    let load = |f| server.load::<Mesh>(GltfAssetLabel::Primitive { mesh: 0, primitive: 0 }.from_asset(f));
    let thick = (surroundings::GRASS.map(load), within(0.0, surroundings::GRASS_THINS));
    let thin = (surroundings::THIN_GRASS.map(load), within(surroundings::GRASS_THINS, surroundings::GRASS_REACH - FADE));
    // the blades' colours are in their mesh; they have one side, seen from both
    let blades = materials.add(StandardMaterial { perceptual_roughness: 0.8, reflectance: 0.15, cull_mode: None, ..default() });
    for (at, kind, turn) in surroundings::lawn() {
        for (kinds, range) in [&thick, &thin] {
            commands.spawn((
                Grass,
                Mesh3d(kinds[kind].clone()),
                MeshMaterial3d(blades.clone()),
                Transform::from_translation(at).with_rotation(turn),
                range.clone(),
                NotShadowCaster,
            ));
        }
    }
}

// ------------------------------------------------------------------ clouds

/// The dome the clouds are painted on; it goes where the eye goes, so nobody gets nearer to them.
#[derive(Component)]
pub struct Clouds;

/// Where the sun is in the picture of the clouds, from its left edge round (radians). The dome is turned so
/// that it is where the game's sun is, or they would be lit from the wrong side.
const SUN_IN_PICTURE: f32 = 214.2 / 360.0 * TAU;

/// Half a sphere seen from inside, with the picture once round it and its top row overhead.
fn dome() -> Mesh {
    let (around, up) = (64, 16);
    let (mut pos, mut uv, mut index) = (Vec::new(), Vec::new(), Vec::new());
    for j in 0..=up {
        for i in 0..=around {
            let (u, v) = (i as f32 / around as f32, j as f32 / up as f32);
            let (a, h) = (u * TAU, (1.0 - v) * TAU / 4.0);
            pos.push([a.sin() * h.cos(), h.sin(), -a.cos() * h.cos()]);
            uv.push([u, v]);
        }
    }
    for j in 0..up {
        for i in 0..around {
            let at = j * (around + 1) + i;
            index.extend([at, at + 1, at + around + 1, at + 1, at + around + 2, at + around + 1]);
        }
    }
    let n = pos.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(index))
}

/// How the dome is turned when the sunlight goes this way.
pub fn clouds_facing(sunlight: Vec3) -> Quat {
    Quat::from_rotation_y(SUN_IN_PICTURE - (-sunlight.x).atan2(sunlight.z))
}

fn spawn_clouds(mut commands: Commands, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    commands.spawn((
        Mesh3d(meshes.add(dome())),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: CLOUD_LIGHT,
            base_color_texture: Some(server.load(crate::look::picture("clouds.png"))),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            fog_enabled: false,
            cull_mode: None,
            ..default()
        })),
        Transform::from_rotation(clouds_facing(room::SUN_TOWARD)).with_scale(Vec3::splat(HORIZON * 0.9)),
        NotShadowCaster,
        NotShadowReceiver,
        Clouds,
    ));
}

/// Clouds in the sun are brighter than white paper, and the camera closes a little for the daylight.
pub const CLOUD_LIGHT: Color = Color::linear_rgb(4.6, 4.6, 4.7);

fn carry_the_sky(camera: Single<&Transform, (With<MainCamera>, Without<Clouds>)>, mut clouds: Query<&mut Transform, With<Clouds>>) {
    for mut t in &mut clouds {
        if t.translation != camera.translation {
            t.translation = camera.translation;
        }
    }
}

// ------------------------------------------------------------------ traffic

#[derive(Component)]
struct Car(usize);

fn spawn_traffic(mut commands: Commands, models: Res<Models>) {
    for i in 0..surroundings::TRAFFIC {
        commands.spawn((WorldAssetRoot(models.get(surroundings::car_file(i))), Transform::default(), Car(i)));
    }
}

/// In the sim's time, like all that moves.
fn drive(game: Res<GameRes>, mut cars: Query<(&Car, &mut Transform)>) {
    let g = &game.0;
    let now = (g.sim.state().tick as f32 + g.alpha()) / TICKS_PER_SECOND as f32;
    for (car, mut t) in &mut cars {
        let p = surroundings::car_at(car.0, now);
        *t = Transform::from_translation(p.pos).with_rotation(Quat::from_rotation_y(p.yaw));
    }
}
