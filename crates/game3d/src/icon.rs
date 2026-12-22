//! The game's icon on its window (`tools/app_icon.py` draws it). The Windows program carries its own
//! (`build.rs`), for the desktop and the task bar.

use bevy::prelude::*;
use bevy::winit::WINIT_WINDOWS;
use winit::window::Icon;

pub struct IconPlugin;

impl Plugin for IconPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, show);
    }
}

/// Windows only take an icon from the main thread, which is what the unused `NonSendMarker` asks for.
fn show(_main_thread: bevy::ecs::system::NonSendMarker, new: Query<Entity, Added<Window>>, mut waiting: Local<Vec<Entity>>) {
    waiting.extend(&new);
    if waiting.is_empty() {
        return;
    }
    WINIT_WINDOWS.with_borrow(|windows| {
        // the window itself may come a frame later
        waiting.retain(|&e| match windows.get_window(e) {
            Some(window) => {
                window.set_window_icon(picture());
                false
            }
            None => true,
        });
    });
}

fn picture() -> Option<Icon> {
    use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
    let png = include_bytes!("../icon/autonation.png");
    let image = Image::from_buffer(png, ImageType::Extension("png"), CompressedImageFormats::NONE, true, ImageSampler::Default, default()).ok()?;
    let (w, h) = (image.width(), image.height());
    Icon::from_rgba(image.data?, w, h).ok()
}

#[test]
fn the_icon_can_be_read() {
    assert!(picture().is_some());
}
