//! Draws the campus that `autonation_client::room` lays out: its models, its lamps, and the bounced light
//! baked for each room by `models/bake.py` (so corners, machines and people far from a lamp are lit as they
//! would be in a real room).

use autonation_client::models::Placed;
use autonation_client::place::{floor_of, level_at};
use autonation_client::room::When;
use autonation_client::{View, room, row, shop};
use bevy::gltf::GltfMaterialName;
use bevy::light::{EnvironmentMapLight, NotShadowCaster};
use bevy::prelude::*;
use bevy::render::view::ColorGrading;

use crate::display::ShadowLamps;
use crate::look::{EXPOSURE_INDOORS, EXPOSURE_OUTDOORS, WEB};
use crate::still::Still;
use crate::world::{DrawSet, ModelSet, Models};
use crate::{GameRes, MainCamera};

pub struct RoomPlugin;

impl Plugin for RoomPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (spawn_rooms, spawn_lamps).after(ModelSet))
            // once the camera is there
            .add_systems(PostStartup, spawn_bounced_light)
            .add_systems(Update, (show_what_is_there, show_the_storey.after(DrawSet), adapt_the_eye, light_the_nearest_lamps, fill_the_room, let_light_through_glass));
        #[cfg(not(target_arch = "wasm32"))]
        app.add_systems(PostUpdate, reach_the_whole_view.after(bevy::light::SimulationLightSystems::AssignLightsToClusters));
    }
}

/// A part of a building, and when it is on show.
#[derive(Component, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Part {
    /// left out of the view from above
    pub roof: bool,
    /// which floor it belongs to: from above, only what is on the floor looked at or under it shows
    pub level: i32,
    pub when: When,
    pub shutter: bool,
    /// one of the details of Runway Row, left out where they can't be seen
    pub detail: bool,
}

/// Something that comes and goes, on whatever storey it is now, or in the back room with this number.
#[derive(Component)]
pub struct OnFloor(pub Option<usize>);

/// A ceiling lamp, by its index in the campus's list.
#[derive(Component)]
struct LampLight(usize);

/// Lamps lit at a time: the nearest ones. The nearest of those cast shadows (`ShadowLamps`), and each of
/// them redraws the scene around it.
const LIT_LAMPS: usize = if WEB { 28 } else { 44 };
/// A lamp further from the eye than this (metres) casts none: out in the yard that is all of them.
const SHADOW_REACH: f32 = 40.0;
/// Pieces of the campus this near each other (metres) are drawn as one: about the size of a room.
const TOGETHER: f32 = 64.0;
/// The baked files are in thousands of cd/m2.
pub const BAKED: f32 = 1000.0;

fn spawn_rooms(mut commands: Commands, models: Res<Models>) {
    for p in &room::campus().pieces {
        let Placed { file, pos, yaw } = p.model;
        let mut e = commands.spawn((
            WorldAssetRoot(models.get(file)),
            Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)),
            Part { roof: p.roof, level: level_at(pos.y), when: p.when, shutter: p.shutter, detail: row::is_detail(file) },
        ));
        if !p.shutter {
            e.insert(crate::row::still(file, Still { within: TOGETHER, forever: true, flat: false, indoors: p.indoors }));
        }
    }
}

fn spawn_lamps(mut commands: Commands) {
    // Every lamp in view costs time per pixel, so the web gets half of them, each twice as bright.
    let brighter = if WEB { 2.0 } else { 1.0 };
    for (i, l) in room::campus().lamps.iter().enumerate().filter(|(_, l)| l.even || !WEB) {
        let [r, g, b] = l.rgb;
        commands.spawn((
            SpotLight {
                intensity: l.lumens * brighter,
                color: Color::linear_rgb(r, g, b),
                range: l.reach,
                radius: 0.4,
                outer_angle: l.angle,
                inner_angle: l.angle * 0.35,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_translation(l.pos).looking_to(Vec3::NEG_Y, Vec3::Z),
            Visibility::Hidden,
            // The shadows of the sun and of every lamp in view share one picture, over 600 MB of it. If lamps
            // came and went as the player looks around, the engine would make a new one each time.
            bevy::camera::visibility::NoFrustumCulling,
            LampLight(i),
        ));
    }
}

/// Reflections and air of each room, in the order of the campus's rooms.
#[derive(Resource)]
struct Air {
    around: Vec<EnvironmentMapLight>,
}

/// The dust in the air: one cloud of it, in the room the player is in.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Component)]
struct Dust;

/// Natively: what each room reflects and the light in its air, inside its walls only. WebGL 2 can't do
/// that, so on the web the reflections of the room the player is in cover the whole scene.
fn spawn_bounced_light(
    mut commands: Commands,
    server: Res<AssetServer>,
    #[cfg(not(target_arch = "wasm32"))] mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<MainCamera>>,
) {
    let rooms = &room::campus().rooms;
    let around: Vec<EnvironmentMapLight> = rooms
        .iter()
        .map(|r| EnvironmentMapLight {
            diffuse_map: server.load(r.light("diffuse")),
            specular_map: server.load(r.light("specular")),
            intensity: BAKED,
            ..default()
        })
        .collect();
    if WEB {
        commands.entity(*camera).insert(around[0].clone());
        commands.insert_resource(Air { around });
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        for (r, light) in rooms.iter().zip(&around) {
            // a little bigger than the room, so the walls' own faces are inside
            let place = Transform::from_translation((r.lo + r.hi) / 2.0).with_scale(r.hi - r.lo + 0.9);
            commands.spawn((LightProbe::new(), light.clone(), place));
            commands.spawn((bevy::light::IrradianceVolume { voxels: server.load(r.light("volume")), intensity: BAKED, ..default() }, place));
        }
        // the skybridge has the air of the floor it leaves from
        let (lo, hi) = room::skybridge();
        let from = rooms.iter().position(|r| r.area.id == "second-floor").unwrap();
        let place = Transform::from_translation((lo + hi) / 2.0).with_scale(hi - lo + Vec3::new(-0.9, 0.2, 0.2));
        commands.spawn((LightProbe::new(), around[from].clone(), place));
        commands.spawn((bevy::light::IrradianceVolume { voxels: server.load(rooms[from].light("volume")), intensity: BAKED, ..default() }, place));
        // the light of the sky and the ground outdoors. It covers everything, but so faintly (the fall-off)
        // that inside a room the room's own light drowns it
        commands.spawn((
            bevy::light::IrradianceVolume { voxels: images.add(daylight()), intensity: BAKED, ..default() },
            LightProbe { falloff: Vec3::splat(100.0) },
            Transform::from_scale(Vec3::splat(3000.0)),
        ));
        // thin dust that shows the light coming through the skylights
        commands.spawn((bevy::light::FogVolume { density_factor: 0.012, absorption: 0.05, scattering: 0.35, ..default() }, room_box(0), Dust));
        commands.insert_resource(Air { around });
    }
}

/// The light outdoors by day: what arrives from the sky above, from the lit ground below, and half of each from the
/// sides.
#[cfg(not(target_arch = "wasm32"))]
fn daylight() -> Image {
    let (sky, ground) = (Vec3::new(1.15, 1.50, 2.05), Vec3::new(0.95, 1.0, 0.70));
    even_light(sky, (sky + ground) / 2.0, ground)
}

/// One point of light, the same everywhere: what arrives from above, from the sides and from below. Laid out as
/// `models/bake.py` does.
#[cfg(not(target_arch = "wasm32"))]
pub fn even_light(sky: Vec3, side: Vec3, ground: Vec3) -> Image {
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let size = Extent3d { width: 1, height: 2, depth_or_array_layers: 3 };
    let mut light = Image::new_fill(size, TextureDimension::D3, &[0; 8], TextureFormat::Rgba16Float, RenderAssetUsages::RENDER_WORLD);
    for (i, c) in [side, side, sky, ground, side, side].into_iter().enumerate() {
        light.set_color_at_3d(0, i as u32 % 2, i as u32 / 2, Color::linear_rgb(c.x, c.y, c.z)).expect("half floats can be set");
    }
    light
}

/// Bevy sorts lights into the parts of the view they reach, and for a room whose middle is behind the eye
/// it misses some: those parts went black. There are few rooms, so each one goes to the whole view.
#[cfg(not(target_arch = "wasm32"))]
fn reach_the_whole_view(
    mut views: Query<&mut bevy::light::cluster::Clusters>,
    reflections: Query<(Entity, &ViewVisibility), (With<LightProbe>, With<EnvironmentMapLight>)>,
    airs: Query<(Entity, &ViewVisibility), With<bevy::light::IrradianceVolume>>,
) {
    use bevy::light::cluster::{ClusterableObjects, ObjectsInClusterCpu};
    let reflections: Vec<Entity> = reflections.iter().filter(|(_, v)| v.get()).map(|(e, _)| e).collect();
    let airs: Vec<Entity> = airs.iter().filter(|(_, v)| v.get()).map(|(e, _)| e).collect();
    for mut view in &mut views {
        let ClusterableObjects::Cpu(parts) = &mut view.clusterable_objects else { continue };
        for part in parts {
            let n = part.counts;
            if n.reflection_probes as usize == reflections.len() && n.irradiance_volumes as usize == airs.len() {
                continue;
            }
            // the list is kept in this order: point lights, spot lights, area lights, reflections, airs, decals
            let (points, spots, areas) = (n.point_lights as usize, n.spot_lights as usize, n.rect_lights as usize);
            let probes = (n.reflection_probes + n.irradiance_volumes) as usize;
            let mut whole = ObjectsInClusterCpu::default();
            for (i, &e) in part.iter().enumerate() {
                if i < points {
                    whole.add_point_light(e);
                } else if i < points + spots {
                    whole.add_spot_light(e);
                } else if i < points + spots + areas {
                    whole.add_rect_light(e);
                }
            }
            reflections.iter().for_each(|&e| whole.add_reflection_probe(e));
            airs.iter().for_each(|&e| whole.add_irradiance_volume(e));
            part.iter().skip(points + spots + areas + probes).for_each(|&e| whole.add_decal(e));
            *part = whole;
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn room_box(i: usize) -> Transform {
    let r = &room::campus().rooms[i];
    Transform::from_translation((r.lo + r.hi) / 2.0).with_scale(r.hi - r.lo)
}

/// The player walked into another room: its air comes with them. Outdoors the last one stays.
fn fill_the_room(
    game: Res<GameRes>,
    air: Option<Res<Air>>,
    mut now: Local<usize>,
    mut camera: Query<&mut EnvironmentMapLight, With<MainCamera>>,
    #[cfg(not(target_arch = "wasm32"))] mut dust: Query<&mut Transform, With<Dust>>,
) {
    let Some(air) = air else { return };
    let Some(i) = room::room_at(looked_from(&game)).filter(|&i| i != *now) else { return };
    *now = i;
    if WEB {
        for mut light in &mut camera {
            *light = air.around[i].clone();
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    for mut t in &mut dust {
        *t = room_box(i);
    }
}

/// The eye on foot; in the view from above, somebody standing at the spot looked at.
fn looked_from(game: &GameRes) -> Vec3 {
    let g = &game.0;
    if g.view == View::Overhead { g.overhead.focus + Vec3::Y * 2.0 } else { g.camera().0 }
}

/// What is there now, and shutters on their way up. From above the roofs are off, and so is everything over
/// the storey looked at.
fn show_what_is_there(game: Res<GameRes>, mut parts: Query<(&Part, &mut Visibility, &mut Transform)>) {
    let g = &game.0;
    let from_above = g.storey();
    let details = from_above.is_some() || row::details_show(g.camera().0);
    for (p, mut v, mut t) in &mut parts {
        let lifted = g.part(p.when, p.shutter);
        let hidden = from_above.is_some_and(|level| p.roof || p.level > level) || lifted.is_none() || p.detail && !details;
        let want = if hidden { Visibility::Hidden } else { Visibility::Inherited };
        if *v != want {
            *v = want;
        }
        if let Some(y) = lifted.map(|l| floor_of(p.level) + l).filter(|y| p.shutter && *y != t.translation.y) {
            t.translation.y = y;
        }
    }
}

/// Machines, belts, items and people upstairs are off the map of the ground floor too. What stands in the back
/// room of a shop is there only while it can be seen.
fn show_the_storey(game: Res<GameRes>, mut things: Query<(&Transform, &OnFloor, &mut Visibility)>, mut last: Local<Option<i32>>) {
    let now = game.0.storey();
    let on_foot = now.is_none() && last.is_none();
    *last = now;
    let shows: Vec<bool> = (0..row::BACK_ROOMS.len()).map(|i| shop::room_shows(&game.0, i)).collect();
    for (at, &OnFloor(room), mut v) in &mut things {
        if on_foot && room.is_none() {
            continue;
        }
        let want = if now.is_some_and(|level| level_at(at.translation.y) > level) || room.is_some_and(|i| !shows[i]) { Visibility::Hidden } else { Visibility::Inherited };
        if *v != want {
            *v = want;
        }
    }
}

/// Walking through a gate, the eye takes a moment to get used to the light. (From above, the roof is
/// off and the view is of the room.)
fn adapt_the_eye(game: Res<GameRes>, time: Res<Time>, mut lens: Single<&mut ColorGrading, With<MainCamera>>, mut settled: Local<bool>) {
    let g = &game.0;
    if autonation_client::cinema::evening(g).is_some() {
        // the old office has its own, and the next shot is a cut
        *settled = false;
        return;
    }
    if g.scene.as_ref().is_some_and(|s| s.cut()) {
        *settled = false;
    }
    let inside = g.view == View::Overhead && g.scene.is_none() || room::indoors(g.camera().0);
    let want = if inside { EXPOSURE_INDOORS } else { EXPOSURE_OUTDOORS };
    let now = lens.global.exposure;
    if (now - want).abs() > 1e-3 {
        let step = if *settled { (time.delta_secs() * 2.0).min(1.0) } else { 1.0 };
        lens.global.exposure = now + (want - now) * step;
    }
    *settled = true;
}

fn light_the_nearest_lamps(game: Res<GameRes>, casting: Res<ShadowLamps>, mut lamps: Query<(&LampLight, &mut SpotLight, &mut Visibility)>) {
    let eye = looked_from(&game);
    let near = room::nearest_lamps(eye, LIT_LAMPS);
    for (lamp, mut light, mut seen) in &mut lamps {
        let place = near.iter().position(|&i| i == lamp.0);
        let shadows = place.is_some_and(|p| !WEB && p < casting.0 && room::campus().lamps[lamp.0].pos.distance(eye) < SHADOW_REACH);
        // The engine lets go of a lamp's shadows only while the lamp is lit. Hidden in the same frame, it would
        // keep the picture they were in for good, up to 600 MB: so it goes dark one frame after its shadows.
        let lit = place.is_some() || (light.shadow_maps_enabled && !shadows);
        let want = if lit { Visibility::Inherited } else { Visibility::Hidden };
        if *seen != want {
            *seen = want;
        }
        if light.shadow_maps_enabled != shadows {
            light.shadow_maps_enabled = shadows;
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
