//! Screenshots from the native build: `--capture=<viewpoint> --shot=<file.png>` opens the game at that
//! viewpoint, waits until it has loaded and settled, saves the picture and quits. `tools/shots.sh`
//! takes the whole set. `--film=<frames>` lets the world run from there and saves that many frames
//! instead, 1/24 of a second of game time apart however long they take to draw: `<file>-000.png`...
//! `--pan=<radians>` turns the head by that much each frame of the film, to see what shimmers;
//! `--walk=<metres>` goes that far forward each frame.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};

use crate::GameRes;
use crate::world::Models;

pub struct ShotPlugin;

impl Plugin for ShotPlugin {
    fn build(&self, app: &mut App) {
        if let Some(path) = crate::lookup("shot") {
            let film = crate::lookup("film").and_then(|n| n.parse().ok()).unwrap_or(0);
            let pan = crate::lookup("pan").and_then(|n| n.parse().ok()).unwrap_or(0.0);
            let walk = crate::lookup("walk").and_then(|n| n.parse().ok()).unwrap_or(0.0);
            let settle = crate::settle(SETTLE);
            app.insert_resource(ShotFile { path, film, pan, walk, settle }).add_systems(Update, take);
        }
    }
}

#[derive(Resource)]
struct ShotFile {
    path: String,
    /// frames of film to save; 0 takes one picture
    film: u32,
    pan: f32,
    walk: f32,
    settle: u32,
}

/// Game time between two frames of a film.
const FILM_STEP: Duration = Duration::from_nanos(1_000_000_000 / 24);

/// Taking a picture: shaders then compile before they are first used (`main` asks for it), or whatever
/// is still waiting for its shader would be missing from the picture.
pub fn wanted() -> bool {
    crate::lookup("shot").is_some()
}

/// Frames after the last texture arrived, for shadows and the sky's light to fill in. `--settle=<frames>`
/// waits for fewer: CI does, where a frame takes seconds, for a picture that is a shade less smooth.
const SETTLE: u32 = 30;

fn take(
    mut commands: Commands,
    file: Res<ShotFile>,
    models: Res<Models>,
    server: Res<AssetServer>,
    mut images: MessageReader<AssetEvent<Image>>,
    mut game: ResMut<GameRes>,
    saved: Local<Arc<AtomicU32>>,
    mut frames: Local<u32>,
) {
    let arrived = images.read().any(|e| matches!(e, AssetEvent::LoadedWithDependencies { .. }));
    if arrived || (*frames == 0 && !models.ready(&server)) {
        *frames = 0;
        return;
    }
    *frames += 1;
    let shots = file.film.max(1);
    if *frames < file.settle || *frames >= file.settle + shots {
        return;
    }
    let mut path = file.path.clone();
    if file.film > 0 {
        game.0.frozen = false;
        game.0.player.yaw += file.pan;
        let ahead = game.0.player.forward().with_y(0.0).normalize() * file.walk;
        game.0.player.feet += ahead;
        commands.insert_resource(TimeUpdateStrategy::ManualDuration(FILM_STEP));
        path = format!("{}-{:03}.png", path.trim_end_matches(".png"), *frames - file.settle);
    }
    let saved = saved.clone();
    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path)).observe(
        move |_: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
            if saved.fetch_add(1, Ordering::Relaxed) + 1 == shots {
                exit.write(AppExit::Success);
            }
        },
    );
}
