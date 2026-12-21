//! The clean industrial look (Ivan's pick, 2026-12-21): a concrete factory floor, grass around it, a
//! hazy sky and late-morning sunlight with shadows; lights on the models glow through bloom. Every
//! entity and item comes from a Blender model (see `world`); the few shapes left (status lamps,
//! markers) keep the flat marker colours and ink outlines of the old sketchbook look (an
//! "inverted hull": a slightly bigger black copy drawn inside-out).

use bevy::image::{ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::light::CascadeShadowConfigBuilder;
use bevy::math::Affine2;
use bevy::prelude::*;
use bevy::render::render_resource::{Face, TextureFormat};
use autonation_client::models::{CELL, Ink};
use autonation_sim::config::{MAP_HEIGHT, MAP_WIDTH};

pub struct LookPlugin;

impl Plugin for LookPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(SKY))
            .insert_resource(GlobalAmbientLight { color: Color::srgb(0.85, 0.9, 1.0), brightness: 450.0, ..default() })
            .add_systems(PreStartup, setup_palette)
            .add_systems(Startup, (spawn_ground, spawn_light))
            .add_systems(PostUpdate, add_mips);
    }
}

pub const SKY: Color = Color::srgb(0.58, 0.74, 0.93);
pub const INK: Color = Color::srgb(0.14, 0.13, 0.16);

fn color(ink: Ink) -> Color {
    let [r, g, b] = ink.rgb();
    Color::srgb(r, g, b)
}

#[derive(Resource)]
pub struct Palette {
    pub inks: Vec<(Ink, Handle<StandardMaterial>)>,
    pub outline: Handle<StandardMaterial>,
    pub ghost_ok: Handle<StandardMaterial>,
    pub ghost_bad: Handle<StandardMaterial>,
    pub highlight: Handle<StandardMaterial>,
}

impl Palette {
    pub fn ink(&self, ink: Ink) -> Handle<StandardMaterial> {
        self.inks.iter().find(|(i, _)| *i == ink).map(|(_, h)| h.clone()).unwrap()
    }
}

fn setup_palette(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>) {
    let inks = Ink::ALL
        .iter()
        .map(|&ink| {
            (
                ink,
                materials.add(StandardMaterial {
                    base_color: color(ink),
                    perceptual_roughness: 0.95,
                    reflectance: 0.05,
                    ..default()
                }),
            )
        })
        .collect();
    let ghost = |c: Color| StandardMaterial { base_color: c, alpha_mode: AlphaMode::Blend, unlit: true, ..default() };
    commands.insert_resource(Palette {
        inks,
        outline: materials.add(StandardMaterial {
            base_color: INK,
            unlit: true,
            cull_mode: Some(Face::Front),
            fog_enabled: false,
            ..default()
        }),
        ghost_ok: materials.add(ghost(Color::srgba(0.35, 0.75, 0.45, 0.45))),
        ghost_bad: materials.add(ghost(Color::srgba(0.9, 0.3, 0.25, 0.45))),
        highlight: materials.add(ghost(Color::srgba(1.0, 0.85, 0.2, 0.30))),
    });
}

/// Repeat a texture across a surface, filtered smoothly at a distance.
fn repeat(s: &mut ImageLoaderSettings) {
    s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..ImageSamplerDescriptor::linear()
    });
}

fn repeat_linear(s: &mut ImageLoaderSettings) {
    repeat(s);
    s.is_srgb = false;
}

/// The factory floor: one concrete slab per grid cell, and grass beyond the map.
fn spawn_ground(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let w = MAP_WIDTH as f32 * CELL;
    let d = MAP_HEIGHT as f32 * CELL;
    let tex = |file: &str, linear: bool| -> Handle<Image> {
        let path = format!("models/textures/{file}");
        if linear { server.load_builder().with_settings(repeat_linear).load(path) } else { server.load_builder().with_settings(repeat).load(path) }
    };
    let slab = Plane3d::new(Vec3::Y, Vec2::new(w / 2.0, d / 2.0)).mesh().build().with_generated_tangents().expect("a plane has UVs");
    commands.spawn((
        Mesh3d(meshes.add(slab)),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color_texture: Some(tex("concrete_color.jpg", false)),
            metallic_roughness_texture: Some(tex("concrete_orm.jpg", true)),
            normal_map_texture: Some(tex("concrete_floor_worn_001_normal.jpg", true)),
            metallic: 1.0,
            perceptual_roughness: 1.0,
            uv_transform: Affine2::from_scale(Vec2::new(MAP_WIDTH as f32, MAP_HEIGHT as f32)),
            ..default()
        })),
        Transform::from_xyz(w / 2.0, 0.0, d / 2.0),
    ));
    // Seams between the slabs: thin dark strips along every grid line.
    let joint = materials.add(StandardMaterial { base_color: Color::srgb(0.16, 0.16, 0.16), perceptual_roughness: 1.0, ..default() });
    let along_x = meshes.add(Cuboid::new(w, 0.01, 0.05));
    let along_z = meshes.add(Cuboid::new(0.05, 0.01, d));
    for i in 0..=MAP_HEIGHT {
        commands.spawn((Mesh3d(along_x.clone()), MeshMaterial3d(joint.clone()), Transform::from_xyz(w / 2.0, 0.004, i as f32 * CELL)));
    }
    for i in 0..=MAP_WIDTH {
        commands.spawn((Mesh3d(along_z.clone()), MeshMaterial3d(joint.clone()), Transform::from_xyz(i as f32 * CELL, 0.004, d / 2.0)));
    }
    // Grass around the site, reaching to the horizon.
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(1200.0)))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.30, 0.40, 0.22),
            perceptual_roughness: 1.0,
            reflectance: 0.0,
            ..default()
        })),
        Transform::from_xyz(w / 2.0, -0.05, d / 2.0),
    ));
}

/// Image files come without smaller versions of themselves; make them, so textures don't shimmer
/// far away (a box filter, once per image as it loads).
fn add_mips(mut events: MessageReader<AssetEvent<Image>>, mut images: ResMut<Assets<Image>>) {
    for event in events.read() {
        let AssetEvent::LoadedWithDependencies { id } = event else { continue };
        let Some(mut image) = images.get_mut(*id) else { continue };
        let desc = &image.texture_descriptor;
        let fmt = desc.format;
        if desc.mip_level_count != 1
            || desc.size.depth_or_array_layers != 1
            || !matches!(fmt, TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm)
        {
            continue;
        }
        let (mut w, mut h) = (desc.size.width as usize, desc.size.height as usize);
        let Some(base) = image.data.take() else { continue };
        let mut data = base.clone();
        let mut level = base;
        let mut levels = 1;
        while w > 1 && h > 1 {
            let (nw, nh) = (w / 2, h / 2);
            let mut next = vec![0u8; nw * nh * 4];
            for y in 0..nh {
                for x in 0..nw {
                    for c in 0..4 {
                        let at = |xx: usize, yy: usize| level[(yy * w + xx) * 4 + c] as u32;
                        let sum = at(2 * x, 2 * y) + at(2 * x + 1, 2 * y) + at(2 * x, 2 * y + 1) + at(2 * x + 1, 2 * y + 1);
                        next[(y * nw + x) * 4 + c] = ((sum + 2) / 4) as u8;
                    }
                }
            }
            data.extend_from_slice(&next);
            level = next;
            (w, h) = (nw, nh);
            levels += 1;
        }
        image.texture_descriptor.mip_level_count = levels;
        image.data = Some(data);
    }
}

/// Late-morning sun, about 40 degrees up, so buildings cast long readable shadows. The web build
/// (WebGL 2) gets a single shadow cascade, so it covers a shorter distance to stay sharp.
fn spawn_light(mut commands: Commands) {
    let reach = if cfg!(target_arch = "wasm32") { 100.0 } else { 150.0 };
    commands.spawn((
        DirectionalLight { illuminance: 13000.0, color: Color::srgb(1.0, 0.95, 0.86), shadow_maps_enabled: true, ..default() },
        Transform::from_xyz(20.0, 50.0, 20.0).looking_at(Vec3::new(64.0, 0.0, 64.0), Vec3::Y),
        CascadeShadowConfigBuilder { maximum_distance: reach, first_cascade_far_bound: 12.0, ..default() }.build(),
    ));
}
