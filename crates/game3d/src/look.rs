//! The look of the world (the clean industrial style, Ivan's pick, 2026-12-21): sun, sky, ground and how
//! the camera sees them. The native build sets the bar (Ivan, 2026-12-21): a real atmosphere, ambient
//! occlusion, light shafts and temporal anti-aliasing. The web build is a demo that runs on WebGL 2,
//! which has none of those, so it gets a plain sky, fog and one shadow cascade. The Garage and its lamps
//! are in `room`. The few shapes left (status lamps, markers) keep the flat marker colours of the old
//! sketchbook look.

use bevy::image::{ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::asset::RenderAssetUsages;
use bevy::light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, NotShadowCaster};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::render_resource::{Face, TextureFormat};
use autonation_client::models::{CELL, Ink};
use autonation_client::place::{floor_of, level_at};
use autonation_client::room::{self, Finish, When};
use autonation_client::settings::Look;
use autonation_client::surroundings;

use crate::room::Part;

pub struct LookPlugin;

impl Plugin for LookPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(SKY))
            .insert_resource(GlobalAmbientLight { color: Color::srgb(0.85, 0.9, 1.0), brightness: AMBIENT, ..default() })
            .insert_resource(DirectionalLightShadowMap { size: if WEB { 2048 } else { 4096 } })
            .add_systems(PreStartup, (setup_palette, sort_lights_on_the_cpu))
            .add_systems(Startup, (spawn_ground, spawn_light))
            .add_systems(PostUpdate, add_mips);
    }
}

/// The web build runs on WebGL 2: no compute shaders, so none of the effects built on them.
pub const WEB: bool = cfg!(target_arch = "wasm32");
/// Light from everywhere. Natively the sky and the baked light of the room do this job.
const AMBIENT: f32 = if WEB { 250.0 } else { 0.0 };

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

/// Which lamps and light probes reach which part of the view: on the GPU the list starts too short for
/// the Garage, and until it has grown the baked light goes missing. There are few enough for the CPU.
fn sort_lights_on_the_cpu(mut settings: ResMut<bevy::light::cluster::GlobalClusterSettings>) {
    settings.gpu_clustering = None;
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

/// Where one of the models' pictures is, which has another format in the desktop download.
pub fn picture(file: &str) -> String {
    #[cfg(not(target_arch = "wasm32"))]
    if crate::files::pictures_are_packed() {
        return format!("models/textures/{}.ktx2", file.rsplit_once('.').map_or(file, |f| f.0));
    }
    format!("models/textures/{file}")
}

/// A flat rectangle of the ground, with its texture coordinates per corner and a shade.
#[derive(Default)]
struct Sheet {
    pos: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    color: Vec<[f32; 4]>,
    index: Vec<u32>,
}

impl Sheet {
    fn quad(&mut self, lo: Vec2, hi: Vec2, y: f32, uv: [[f32; 2]; 4], shade: f32) {
        let at = self.pos.len() as u32;
        self.pos.extend([[lo.x, y, lo.y], [lo.x, y, hi.y], [hi.x, y, hi.y], [hi.x, y, lo.y]]);
        self.uv.extend(uv);
        self.color.extend([[shade, shade, shade, 1.0]; 4]);
        self.index.extend([at, at + 1, at + 2, at, at + 2, at + 3]);
    }

    fn mesh(self) -> Mesh {
        let n = self.pos.len();
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; n])
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.color)
            .with_inserted_indices(Indices::U32(self.index))
            .with_generated_tangents()
            .expect("the ground has UVs")
    }
}

/// How a kind of floor looks: its texture and the ground its pattern covers in metres, colour, roughness,
/// and the seams across each cell (how many ways it is cut, and their colour).
struct Laid {
    texture: &'static str,
    normal: &'static str,
    covers: f32,
    tint: Color,
    rough: f32,
    cuts: u32,
    seam: Color,
}

fn laid(finish: Finish) -> Laid {
    let concrete = Laid {
        texture: "concrete",
        normal: "concrete_floor_worn_001",
        covers: CELL,
        tint: Color::WHITE,
        rough: 0.75,
        cuts: 1,
        seam: Color::srgb(0.33, 0.32, 0.30),
    };
    match finish {
        Finish::Concrete | Finish::Built => concrete,
        Finish::Polished => Laid { tint: Color::srgb(1.0, 0.97, 0.92), rough: 0.42, ..concrete },
        Finish::Carpet => Laid {
            texture: "carpet",
            normal: "dirty_carpet",
            covers: CELL / 2.0,
            // lighter than the carpet inside the machines, or the shade under the windows is black
            tint: Color::linear_rgb(1.35, 1.75, 1.75),
            rough: 1.0,
            cuts: 2,
            seam: Color::srgb(0.13, 0.15, 0.18),
        },
        Finish::Epoxy => Laid { texture: "white", tint: Color::srgb(0.72, 0.82, 0.82), rough: 0.40, seam: Color::srgb(0.45, 0.52, 0.52), ..concrete },
        Finish::Raised => Laid { texture: "white", tint: Color::srgb(0.70, 0.73, 0.78), rough: 0.55, cuts: 4, seam: Color::srgb(0.16, 0.17, 0.20), ..concrete },
    }
}

/// The floors of the campus (`room::tiles`: one slab per grid cell, each laid its own way), the painted
/// lines round the grids, and grass everywhere else.
fn spawn_ground(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let tex = |file: String, linear: bool| -> Handle<Image> {
        let path = picture(&file);
        if linear { server.load_builder().with_settings(repeat_linear).load(path) } else { server.load_builder().with_settings(repeat).load(path) }
    };
    // nothing here casts a shadow: it is what shadows fall on
    let flat = |c: Color, rough: f32| StandardMaterial { base_color: c, perceptual_roughness: rough, reflectance: 0.3, ..default() };
    let none = [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]];
    let part = |y: f32| Part { roof: false, level: level_at(y), when: When::Always, shutter: false, detail: false };
    // one sheet for each kind of floor on each storey
    let tiles = room::tiles();
    let mut kinds: Vec<(Finish, i32)> = tiles.iter().map(|t| (t.finish, level_at(t.y))).collect();
    kinds.sort_by_key(|k| (k.0 as u8, k.1));
    kinds.dedup();
    for (finish, level) in kinds {
        let look = laid(finish);
        let (mut slabs, mut seams) = (Sheet::default(), Sheet::default());
        for t in tiles.iter().filter(|t| t.finish == finish && level_at(t.y) == level) {
            // the pattern goes by the cell, turned; a slab cut short shows part of it
            let turn = |p: Vec2| {
                let f = p / look.covers;
                let q = match t.turns {
                    0 => f,
                    1 => Vec2::new(f.y, -f.x),
                    2 => -f,
                    _ => Vec2::new(-f.y, f.x),
                };
                q.to_array()
            };
            let uv = [t.lo, Vec2::new(t.lo.x, t.hi.y), t.hi, Vec2::new(t.hi.x, t.lo.y)].map(turn);
            slabs.quad(t.lo, t.hi, t.y, uv, t.shade);
            // thin dark strips along its north and west edges, and across it
            let e = 0.018;
            let step = CELL / look.cuts as f32;
            for k in 0..look.cuts {
                let cell = (t.lo / CELL + 1e-3).floor() * CELL + k as f32 * step;
                if cell.x >= t.lo.x - 1e-3 && cell.x < t.hi.x {
                    seams.quad(Vec2::new(cell.x - e, t.lo.y), Vec2::new(cell.x + e, t.hi.y), t.y + 0.003, none, 1.0);
                }
                if cell.y >= t.lo.y - 1e-3 && cell.y < t.hi.y {
                    seams.quad(Vec2::new(t.lo.x, cell.y - e), Vec2::new(t.hi.x, cell.y + e), t.y + 0.003, none, 1.0);
                }
            }
        }
        let y = floor_of(level);
        commands.spawn((
            Mesh3d(meshes.add(slabs.mesh())),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: look.tint,
                base_color_texture: Some(tex(format!("{}_color.jpg", look.texture), false)),
                metallic_roughness_texture: Some(tex(format!("{}_orm.jpg", look.texture), true)),
                normal_map_texture: Some(tex(format!("{}_normal.jpg", look.normal), true)),
                metallic: 1.0,
                perceptual_roughness: look.rough,
                ..default()
            })),
            part(y),
            NotShadowCaster,
        ));
        commands.spawn((Mesh3d(meshes.add(seams.mesh())), MeshMaterial3d(materials.add(flat(look.seam, 1.0))), part(y), NotShadowCaster));
    }
    let yellow = materials.add(flat(Color::srgb(0.80, 0.58, 0.10), 0.7));
    for level in [0, 1] {
        let mut paint = Sheet::default();
        for (lo, hi, y) in room::painted_lines().into_iter().filter(|l| level_at(l.2) == level) {
            paint.quad(lo, hi, y + 0.006, none, 1.0);
        }
        commands.spawn((Mesh3d(meshes.add(paint.mesh())), MeshMaterial3d(yellow.clone()), part(floor_of(level)), NotShadowCaster));
    }
    // Grass around the site, reaching to the horizon, lighter and darker in broad patches so that it
    // doesn't look like the same few metres over and over.
    let (lo, hi) = room::bounds();
    let middle = (lo + hi) / 2.0;
    let mut lawn = Sheet::default();
    let patch = 12.5;
    for i in -88..88 {
        for k in -88..88 {
            let at = middle + Vec2::new(i as f32, k as f32) * patch;
            let end = at + patch;
            let corners = [at, Vec2::new(at.x, end.y), end, Vec2::new(end.x, at.y)];
            lawn.quad(at, end, -0.05, corners.map(|p| (p / 5.0).to_array()), 1.0);
            let n = lawn.color.len();
            for (c, p) in lawn.color[n - 4..].iter_mut().zip(corners) {
                let wave = (p.x * 0.031).sin() * (p.y * 0.043).cos() + (p.x * 0.017 - p.y * 0.023).sin();
                // smaller spots, some of them dry
                let spot = (p.x * 0.17 + 2.0 * (p.y * 0.06).sin()).sin() * (p.y * 0.21 + 2.0 * (p.x * 0.05).cos()).sin();
                let dry = (spot - 0.35).max(0.0) * 0.45;
                let shade = 0.80 + 0.10 * wave + 0.07 * spot;
                *c = [shade * (1.0 + 0.05 * wave + dry), shade * (1.0 + 0.2 * dry), shade * (0.95 - 0.2 * dry), 1.0];
            }
        }
    }
    // the town's own ground, between its blocks
    let mut town = Sheet::default();
    for (lo, hi) in surroundings::paved() {
        let corners = [lo, Vec2::new(lo.x, hi.y), hi, Vec2::new(hi.x, lo.y)];
        town.quad(lo, hi, -0.02, corners.map(|p| (p / 4.0).to_array()), 1.0);
    }
    commands.spawn((
        Mesh3d(meshes.add(town.mesh())),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color_texture: Some(tex("asphalt_color.jpg".into(), false)),
            perceptual_roughness: 0.95,
            reflectance: 0.2,
            ..default()
        })),
        NotShadowCaster,
    ));
    commands.spawn((
        Mesh3d(meshes.add(lawn.mesh())),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color_texture: Some(tex("grass_color.jpg".into(), false)),
            normal_map_texture: Some(tex("leafy_grass_normal.jpg".into(), true)),
            perceptual_roughness: 1.0,
            reflectance: 0.1,
            ..default()
        })),
        NotShadowCaster,
    ));
}

/// Image files (but for packed ones) come without smaller versions of themselves; make them, so textures don't shimmer
/// far away (a box filter, once per image as it loads). To save memory, on the web they then live on the
/// graphics card only, and a phone gets them at half size (a quarter of the memory).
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
        let half = crate::on_a_phone() && w > 512 && h > 512;
        let mut data = if half { Vec::new() } else { base.clone() };
        let mut level = base;
        let mut levels = if half { 0 } else { 1 };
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
        if half {
            image.texture_descriptor.size.width /= 2;
            image.texture_descriptor.size.height /= 2;
        }
        image.texture_descriptor.mip_level_count = levels;
        image.data = Some(data);
        if WEB {
            image.asset_usage = RenderAssetUsages::RENDER_WORLD;
        }
    }
}

/// The sun's shadows, drawn in `n` rings around the eye.
pub fn sun_rings(n: usize) -> bevy::light::CascadeShadowConfig {
    // The web build gets a single one, so it covers a shorter distance to stay sharp.
    let reach = if WEB { 100.0 } else { 160.0 };
    CascadeShadowConfigBuilder { num_cascades: n, maximum_distance: reach, first_cascade_far_bound: 14.0, ..default() }.build()
}

/// Shade in the corners and light in the air: what of them a quality preset has.
#[cfg(not(target_arch = "wasm32"))]
pub fn air_and_corners(camera: &mut EntityCommands, look: &Look) {
    use bevy::pbr::{ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel as Level};
    match look.corner_shade {
        0 => camera.remove::<ScreenSpaceAmbientOcclusion>(),
        n => camera.insert(ScreenSpaceAmbientOcclusion { quality_level: if n == 1 { Level::Medium } else { Level::High }, radius: 1.0, ..default() }),
    };
    if look.light_shafts {
        camera.insert(bevy::light::VolumetricFog { ambient_intensity: 0.0, ..default() });
    } else {
        camera.remove::<bevy::light::VolumetricFog>();
    }
}

#[cfg(target_arch = "wasm32")]
pub fn air_and_corners(_: &mut EntityCommands, _: &Look) {}

/// The sun (see `room::SUN_TOWARD`), and natively the air it shines through.
fn spawn_light(mut commands: Commands, #[cfg(not(target_arch = "wasm32"))] mut media: ResMut<Assets<bevy::light::atmosphere::ScatteringMedium>>) {
    let [r, g, b] = room::SUN_RGB;
    #[allow(unused_mut, unused_variables)]
    let mut sun = commands.spawn((
        DirectionalLight { illuminance: room::SUN_LUX, color: Color::linear_rgb(r, g, b), shadow_maps_enabled: true, ..default() },
        Transform::default().looking_to(room::SUN_TOWARD, Vec3::Y),
        // natively in three rings, each as sharp as its distance needs: every one draws the scene again
        sun_rings(if WEB { 1 } else { 3 }),
    ));
    #[cfg(not(target_arch = "wasm32"))]
    {
        // The air dims and warms sunlight by itself, so above it the light is white and stronger.
        sun.insert((
            DirectionalLight { illuminance: room::SUN_LUX * 1.3, color: Color::WHITE, shadow_maps_enabled: true, ..default() },
            bevy::light::SunDisk::EARTH,
            bevy::light::VolumetricLight,
        ));
        commands.spawn(bevy::light::Atmosphere::earth(media.add(bevy::light::atmosphere::ScatteringMedium::earth(256, 256))));
    }
}

/// How much brighter (in stops) the picture is made: the eye opens up indoors and closes in daylight.
pub const EXPOSURE_INDOORS: f32 = 0.4;
pub const EXPOSURE_OUTDOORS: f32 = -0.8;

/// How the camera sees: glow around bright things, and tonemapping that keeps the lamps' colours
/// (TonyMcMapface) after a little more contrast.
pub fn lens() -> impl Bundle {
    use bevy::core_pipeline::tonemapping::Tonemapping;
    use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};
    let section = ColorGradingSection { contrast: 1.06, ..default() };
    (
        Bloom { intensity: 0.08, ..Bloom::NATURAL },
        Tonemapping::TonyMcMapface,
        ColorGrading {
            global: ColorGradingGlobal { exposure: EXPOSURE_INDOORS, post_saturation: 1.08, ..default() },
            shadows: section,
            midtones: section,
            highlights: section,
        },
        #[cfg(target_arch = "wasm32")]
        // a phone's pixels are too small to see jagged edges, and smoothing them takes four times the memory
        if crate::on_a_phone() { Msaa::Off } else { Msaa::Sample4 },
        #[cfg(target_arch = "wasm32")]
        bevy::pbr::DistanceFog { color: SKY, falloff: bevy::pbr::FogFalloff::Linear { start: 150.0, end: 840.0 }, ..default() },
        #[cfg(not(target_arch = "wasm32"))]
        (
            Msaa::Off,
            // Smoothed over the last frames: thin bars, cables and trusses, less than a pixel wide far away,
            // otherwise break up and shimmer as the player moves (SMAA only sees one frame; MSAA rules out
            // the ambient occlusion). The sharpening gives back what that softens.
            bevy::anti_alias::taa::TemporalAntiAliasing::default(),
            bevy::anti_alias::contrast_adaptive_sharpening::ContrastAdaptiveSharpening {
                enabled: true,
                sharpening_strength: 0.45,
                ..default()
            },
            bevy::pbr::AtmosphereSettings::default(),
            // the sky lights the yard; the room has its own baked light
            bevy::light::AtmosphereEnvironmentMapLight::default(),
        ),
    )
}
