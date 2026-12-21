//! Draws the Garage that `autonation_client::room` lays out: its models, its lamps, and the bounced light
//! baked for it by `models/bake.py` (so corners, machines and people far from a lamp are lit as they
//! would be in a real room).

use autonation_client::{View, room};
use bevy::gltf::GltfMaterialName;
use bevy::light::{EnvironmentMapLight, NotShadowCaster};
use bevy::prelude::*;
use bevy::render::view::ColorGrading;

use crate::look::{EXPOSURE_INDOORS, EXPOSURE_OUTDOORS, WEB};
use crate::world::{ModelSet, Models};
use crate::{GameRes, MainCamera};

pub struct RoomPlugin;

impl Plugin for RoomPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (spawn_room, spawn_lamps).after(ModelSet))
            // once the camera is there
            .add_systems(PostStartup, spawn_bounced_light)
            .add_systems(Update, (open_roof, adapt_the_eye, shadows_near_the_eye, let_light_through_glass));
    }
}

/// Hidden in the view from above.
#[derive(Component)]
struct Roof;

/// A ceiling lamp, by its index in the room's list.
#[derive(Component)]
struct LampLight(usize);

/// Lamps that cast shadows at a time: the nearest ones (each redraws the scene around it).
const SHADOW_LAMPS: usize = if WEB { 0 } else { 6 };
/// The baked files are in thousands of cd/m2.
const BAKED: f32 = 1000.0;

fn spawn_room(mut commands: Commands, models: Res<Models>) {
    for p in &room::garage().pieces {
        let at = Transform::from_translation(p.model.pos).with_rotation(Quat::from_rotation_y(p.model.yaw));
        let mut e = commands.spawn((WorldAssetRoot(models.get(p.model.file)), at));
        if p.roof {
            e.insert(Roof);
        }
    }
}

fn spawn_lamps(mut commands: Commands) {
    // Every lamp in view costs time per pixel, so the web gets half of them, each twice as bright.
    let every = if WEB { 2 } else { 1 };
    for (i, l) in room::garage().lamps.iter().enumerate().filter(|(i, _)| (i + i / room::LAMPS_ACROSS) % every == 0) {
        let [r, g, b] = l.rgb;
        commands.spawn((
            SpotLight {
                intensity: l.lumens * every as f32,
                color: Color::linear_rgb(r, g, b),
                range: l.reach,
                radius: 0.4,
                outer_angle: l.angle,
                inner_angle: l.angle * 0.35,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_translation(l.pos).looking_to(Vec3::NEG_Y, Vec3::Z),
            LampLight(i),
        ));
    }
}

/// Natively: what the room reflects and the light in its air, inside its walls only. WebGL 2 can't do
/// that, so on the web the same reflections cover the whole scene.
fn spawn_bounced_light(mut commands: Commands, server: Res<AssetServer>, camera: Single<Entity, With<MainCamera>>) {
    let around = EnvironmentMapLight {
        diffuse_map: server.load("light/garage_diffuse.ktx2"),
        specular_map: server.load("light/garage_specular.ktx2"),
        intensity: BAKED,
        ..default()
    };
    if WEB {
        commands.entity(*camera).insert(around);
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (lo, hi) = room::inner();
        let size = Vec3::new(hi.x - lo.x, room::ROOF, hi.y - lo.y);
        // a little bigger than the room, so the walls' own faces are inside
        let place = Transform::from_xyz((lo.x + hi.x) / 2.0, room::ROOF / 2.0, (lo.y + hi.y) / 2.0).with_scale(size + 0.9);
        commands.spawn((LightProbe::new(), around, place));
        commands.spawn((bevy::light::IrradianceVolume { voxels: server.load("light/garage_volume.ktx2"), intensity: BAKED, ..default() }, place));
        // thin dust that shows the light coming through the skylights
        commands.spawn((
            bevy::light::FogVolume { density_factor: 0.012, absorption: 0.05, scattering: 0.35, ..default() },
            Transform { scale: size, ..place },
        ));
    }
}

fn open_roof(game: Res<GameRes>, mut roof: Query<&mut Visibility, With<Roof>>) {
    let want = if game.0.view == View::Overhead { Visibility::Hidden } else { Visibility::Inherited };
    for mut v in &mut roof {
        if *v != want {
            *v = want;
        }
    }
}

/// Walking through a gate, the eye takes a moment to get used to the light. (From above, the roof is
/// off and the view is of the room.)
fn adapt_the_eye(game: Res<GameRes>, time: Res<Time>, mut lens: Single<&mut ColorGrading, With<MainCamera>>, mut settled: Local<bool>) {
    let inside = game.0.view == View::Overhead || room::indoors(game.0.camera().0);
    let want = if inside { EXPOSURE_INDOORS } else { EXPOSURE_OUTDOORS };
    let now = lens.global.exposure;
    if (now - want).abs() > 1e-3 {
        let step = if *settled { (time.delta_secs() * 2.0).min(1.0) } else { 1.0 };
        lens.global.exposure = now + (want - now) * step;
    }
    *settled = true;
}

fn shadows_near_the_eye(game: Res<GameRes>, mut lamps: Query<(&LampLight, &mut SpotLight)>) {
    let near = room::nearest_lamps(game.0.camera().0, SHADOW_LAMPS);
    for (lamp, mut light) in &mut lamps {
        let want = near.contains(&lamp.0);
        if light.shadow_maps_enabled != want {
            light.shadow_maps_enabled = want;
        }
    }
}

/// Window panes don't stop the sun.
fn let_light_through_glass(mut commands: Commands, added: Query<(Entity, &GltfMaterialName), Added<GltfMaterialName>>) {
    for (e, name) in &added {
        if name.0 == "glass" {
            commands.entity(e).insert(NotShadowCaster);
        }
    }
}
