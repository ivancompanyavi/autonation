//! Screenshots from the native build: `--capture=<viewpoint> --shot=<file.png>` opens the game at that
//! viewpoint, waits until it has loaded and settled, saves the picture and quits. `tools/shots.sh`
//! takes the whole set.

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};

use crate::world::Models;

pub struct ShotPlugin;

impl Plugin for ShotPlugin {
    fn build(&self, app: &mut App) {
        if let Some(path) = crate::lookup("shot") {
            app.insert_resource(ShotFile(path)).add_systems(Update, take);
        }
    }
}

#[derive(Resource)]
struct ShotFile(String);

/// Taking a picture: shaders then compile before they are first used (`main` asks for it), or whatever
/// is still waiting for its shader would be missing from the picture.
pub fn wanted() -> bool {
    crate::lookup("shot").is_some()
}

/// Frames after the last texture arrived, for shadows and the sky's light to fill in.
const SETTLE: u32 = 30;

fn take(
    mut commands: Commands,
    file: Res<ShotFile>,
    models: Res<Models>,
    server: Res<AssetServer>,
    mut images: MessageReader<AssetEvent<Image>>,
    mut frames: Local<u32>,
) {
    let arrived = images.read().any(|e| matches!(e, AssetEvent::LoadedWithDependencies { .. }));
    if arrived || (*frames == 0 && !models.ready(&server)) {
        *frames = 0;
        return;
    }
    *frames += 1;
    if *frames == SETTLE {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(file.0.clone()))
            .observe(|_: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
                exit.write(AppExit::Success);
            });
    }
}
