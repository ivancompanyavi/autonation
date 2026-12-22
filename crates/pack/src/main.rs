//! Turns the pictures of the 3D models into what a graphics card reads as it is, for the desktop download:
//!
//!     cargo run --release -p autonation-pack -- <assets folder>
//!
//! It changes that folder in place, so give it a copy (`crates/game3d/tools/package.sh` does). Every picture in
//! `models/textures/` becomes a KTX2 file with its smaller versions, BC7 for colours and BC5 for normal
//! maps, and the models are pointed at them. They take a quarter of the memory on the card, and the game neither
//! decodes nor shrinks them when it starts. Not for the web: a phone's graphics chip can't read them.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::{env, fs, thread};

use ctt::encoders::Encoder;
use ctt::{AlphaMode, ColorSpace, Container, ConvertSettings, Format, FormatDesc, ImageRef, SurfaceRef, TargetFormat, TextureKind};
use serde_json::Value;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

fn main() -> Result<()> {
    let assets = PathBuf::from(env::args().nth(1).ok_or("usage: autonation-pack <assets folder>")?);
    let models = assets.join("models");
    let pictures = files(&models.join("textures"), &["jpg", "png"])?;
    let (before, after) = pack_all(&pictures)?;
    for model in files(&models, &["gltf"])? {
        let json = point_at_packed(&fs::read_to_string(&model)?).map_err(|e| format!("{}: {e}", model.display()))?;
        fs::write(&model, json)?;
    }
    println!("packed {} pictures: {before} MB on the graphics card before, {after} MB now", pictures.len());
    Ok(())
}

fn files(folder: &Path, kinds: &[&str]) -> Result<Vec<PathBuf>> {
    let mut all: Vec<PathBuf> = fs::read_dir(folder).map_err(|e| format!("{}: {e}", folder.display()))?.map(|f| Ok(f?.path())).collect::<Result<_>>()?;
    all.retain(|f| f.extension().is_some_and(|e| kinds.iter().any(|k| e == *k)));
    all.sort();
    Ok(all)
}

/// Packs each picture and removes the old one. Returns the megabytes they take on the graphics card, before and after.
fn pack_all(pictures: &[PathBuf]) -> Result<(usize, usize)> {
    let left = Mutex::new(pictures.iter());
    let work = || -> Result<usize> {
        let mut pixels = 0;
        loop {
            let Some(from) = left.lock().expect("no other thread failed").next() else { return Ok(pixels) };
            let picture = image::open(from)?.into_rgba8();
            pixels += (picture.width() * picture.height()) as usize;
            let packed = pack(picture, Use::of(from)).map_err(|e| format!("{}: {e}", from.display()))?;
            fs::write(from.with_extension("ktx2"), packed)?;
            fs::remove_file(from)?;
        }
    };
    let threads = thread::available_parallelism().map_or(4, usize::from);
    let pixels = thread::scope(|s| {
        let all: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
        all.into_iter().map(|t| t.join().expect("a thread stopped")).sum::<Result<usize>>()
    })?;
    // the smaller versions add a third; a packed pixel takes one byte instead of four
    let megabytes = pixels * 4 / 3 / 1_000_000;
    Ok((megabytes * 4, megabytes))
}

/// What a picture is for, by its name (`textures.py`).
#[derive(Clone, Copy, PartialEq, Debug)]
enum Use {
    Colour,
    /// occlusion, roughness, metalness: numbers, not colours
    Surface,
    Normal,
}

impl Use {
    fn of(file: &Path) -> Use {
        let name = file.file_stem().and_then(|n| n.to_str()).unwrap_or_default();
        if name.ends_with("_normal") {
            Use::Normal
        } else if name.ends_with("_orm") {
            Use::Surface
        } else {
            Use::Colour
        }
    }
}

fn pack(picture: image::RgbaImage, what: Use) -> Result<Vec<u8>> {
    let (width, height) = picture.dimensions();
    if width % 4 != 0 || height % 4 != 0 {
        return Err(format!("{width} x {height}: the sides must be multiples of 4").into());
    }
    let (color_space, from, to) = match what {
        Use::Colour => (ColorSpace::Srgb, Format::R8G8B8A8_SRGB, Format::BC7_SRGB_BLOCK),
        Use::Surface => (ColorSpace::Linear, Format::R8G8B8A8_UNORM, Format::BC7_UNORM_BLOCK),
        // two numbers for each pixel, each finer than BC7 has them; the shader works out the third
        Use::Normal => (ColorSpace::Linear, Format::R8G8B8A8_UNORM, Format::BC5_UNORM_BLOCK),
    };
    let levels = smaller(picture);
    let surfaces = levels.iter().map(|l| SurfaceRef { data: l.as_raw(), width: l.width(), height: l.height(), depth: 1, stride: l.width() * 4, slice_stride: 0 });
    let desc = FormatDesc { format: from, color_space, alpha: AlphaMode::Straight };
    let settings = ConvertSettings {
        format: Some(TargetFormat::Compressed { encoder: Encoder::Auto, format: to }),
        allow_discarding_alpha: what == Use::Normal,
        ..Default::default()
    };
    Ok(ctt::convert_and_encode(ImageRef { surfaces: vec![surfaces.collect()], kind: TextureKind::Texture2D, desc }, settings, Container::ktx2_zstd(9))?)
}

/// The picture and its smaller versions, each half the last. Made as the game makes them for pictures that aren't
/// packed (`add_mips` in look.rs), or grass and leaves would be paler in the download than in every other build.
fn smaller(picture: image::RgbaImage) -> Vec<image::RgbaImage> {
    let mut all = vec![picture];
    while let Some(last) = all.last().filter(|p| p.width() > 1 && p.height() > 1) {
        let next = image::RgbaImage::from_fn(last.width() / 2, last.height() / 2, |x, y| {
            let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, j)| last.get_pixel(2 * x + i, 2 * y + j).0);
            image::Rgba(std::array::from_fn(|c| ((four.iter().map(|p| p[c] as u32).sum::<u32>() + 2) / 4) as u8))
        });
        all.push(next);
    }
    all
}

/// The same model with the packed pictures in place of the old ones.
fn point_at_packed(gltf: &str) -> Result<String> {
    let mut model: Value = serde_json::from_str(gltf)?;
    for image in model.get_mut("images").and_then(Value::as_array_mut).into_iter().flatten() {
        let uri = image["uri"].as_str().ok_or("a picture inside the model file")?;
        let packed = Path::new(uri).with_extension("ktx2");
        image["uri"] = packed.to_str().ok_or("an odd name")?.into();
        image["mimeType"] = "image/ktx2".into();
    }
    Ok(serde_json::to_string(&model)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_says_what_a_picture_is_for() {
        assert_eq!(Use::of(Path::new("a/steel_color.jpg")), Use::Colour);
        assert_eq!(Use::of(Path::new("a/person_senior.jpg")), Use::Colour);
        assert_eq!(Use::of(Path::new("a/steel_orm.jpg")), Use::Surface);
        assert_eq!(Use::of(Path::new("a/blue_metal_plate_normal.jpg")), Use::Normal);
    }

    #[test]
    fn a_model_points_at_the_packed_pictures() {
        let old = r#"{"asset":{"version":"2.0"},"images":[{"mimeType":"image/jpeg","name":"steel","uri":"textures/steel_color.jpg"}]}"#;
        let new: Value = serde_json::from_str(&point_at_packed(old).unwrap()).unwrap();
        assert_eq!(new["images"][0]["uri"], "textures/steel_color.ktx2");
        assert_eq!(new["images"][0]["name"], "steel");
        assert_eq!(new["asset"]["version"], "2.0");
    }

    #[test]
    fn a_picture_comes_out_with_its_smaller_versions() {
        let picture = image::RgbaImage::from_fn(16, 16, |x, y| image::Rgba([x as u8 * 16, y as u8 * 16, 128, 255]));
        for what in [Use::Colour, Use::Surface, Use::Normal] {
            let packed = pack(picture.clone(), what).unwrap();
            assert_eq!(&packed[1..7], b"KTX 20", "{what:?}");
            // levels, in the file's header: 16, 8, 4, 2, 1
            assert_eq!(packed[40], 5, "{what:?}");
        }
        assert!(pack(image::RgbaImage::new(15, 16), Use::Colour).is_err());
    }
}
