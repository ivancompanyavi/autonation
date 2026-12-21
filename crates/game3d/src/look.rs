//! The sketchbook look in 3D (from the spike): graph-paper ground, paper sky, flat marker colours and
//! ink outlines (an "inverted hull": a slightly bigger black copy drawn inside-out).

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::math::Affine2;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, Face, TextureDimension, TextureFormat};
use autonation_client::models::{CELL, Ink};
use autonation_sim::config::{MAP_HEIGHT, MAP_WIDTH};

pub struct LookPlugin;

impl Plugin for LookPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(PAPER_SKY))
            .insert_resource(GlobalAmbientLight { color: Color::WHITE, brightness: 900.0, ..default() })
            .add_systems(PreStartup, setup_palette)
            .add_systems(Startup, (spawn_ground, spawn_light));
    }
}

pub const PAPER_SKY: Color = Color::srgb(0.93, 0.91, 0.86);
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

/// One square of graph paper, tiled once per grid cell: a blue line on two edges and a
/// fainter half line. Comes with hand-made mip levels so it doesn't shimmer far away.
fn graph_paper() -> Image {
    const N: usize = 128;
    let paper = [246.0f32, 241.0, 228.0];
    let line = [150.0f32, 180.0, 220.0];
    let half = [214.0f32, 223.0, 235.0];
    let mut level: Vec<[f32; 3]> = Vec::with_capacity(N * N);
    for y in 0..N {
        for x in 0..N {
            let edge = x < 3 || y < 3;
            let mid = (N / 2..N / 2 + 2).contains(&x) || (N / 2..N / 2 + 2).contains(&y);
            level.push(if edge { line } else if mid { half } else { paper });
        }
    }
    let mut data = Vec::new();
    let mut size = N;
    let mut levels = 0;
    loop {
        for p in &level {
            data.extend_from_slice(&[p[0] as u8, p[1] as u8, p[2] as u8, 255]);
        }
        levels += 1;
        if size == 1 {
            break;
        }
        let next = size / 2;
        let mut down = Vec::with_capacity(next * next);
        for y in 0..next {
            for x in 0..next {
                let mut acc = [0.0f32; 3];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let p = level[(2 * y + dy) * size + 2 * x + dx];
                    for c in 0..3 {
                        acc[c] += p[c] / 4.0;
                    }
                }
                down.push(acc);
            }
        }
        level = down;
        size = next;
    }
    let mut image = Image::new_uninit(
        Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = levels;
    image.data = Some(data);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

fn spawn_ground(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let w = MAP_WIDTH as f32 * CELL;
    let d = MAP_HEIGHT as f32 * CELL;
    let paper = images.add(graph_paper());
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::new(Vec3::Y, Vec2::new(w / 2.0, d / 2.0)))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color_texture: Some(paper),
            uv_transform: Affine2::from_scale(Vec2::new(MAP_WIDTH as f32, MAP_HEIGHT as f32)),
            perceptual_roughness: 1.0,
            reflectance: 0.0,
            ..default()
        })),
        Transform::from_xyz(w / 2.0, 0.0, d / 2.0),
    ));
    // The desk the sheet lies on, reaching to the horizon.
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(1200.0)))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.72, 0.60, 0.45),
            perceptual_roughness: 1.0,
            reflectance: 0.0,
            ..default()
        })),
        Transform::from_xyz(w / 2.0, -0.05, d / 2.0),
    ));
}

fn spawn_light(mut commands: Commands) {
    commands.spawn((
        DirectionalLight { illuminance: 6000.0, shadow_maps_enabled: true, ..default() },
        Transform::from_xyz(40.0, 80.0, 30.0).looking_at(Vec3::new(64.0, 0.0, 64.0), Vec3::Y),
    ));
}
