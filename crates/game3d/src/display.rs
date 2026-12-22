//! Applies the player's settings to the window and to how much is drawn: full screen, resolution, waiting
//! for the screen, and the quality preset. What there is to choose, and what a preset asks for, is in
//! `autonation_client::settings`. Pictures and measurements (`--capture`) and a size given with `--size` are
//! left as asked. In a browser the page decides about the window, and there is one plain quality.

use autonation_client::settings::{Quality, WINDOW};
use bevy::light::DirectionalLightShadowMap;
use bevy::prelude::*;
use bevy::window::{Monitor, MonitorSelection, OnMonitor, PresentMode, VideoModeSelection, WindowMode};

use crate::outdoors::Grass;
use crate::look::{self, WEB};
use crate::{GameRes, MainCamera, ParamsRes};

pub struct DisplayPlugin;

impl Plugin for DisplayPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ShadowLamps>().add_systems(Update, (list_resolutions, fit_window.after(list_resolutions), apply_quality).run_if(as_the_player_likes));
    }
}

fn as_the_player_likes(params: Res<ParamsRes>) -> bool {
    params.0.capture.is_none()
}

/// Ceiling lamps that cast shadows at a time.
#[derive(Resource)]
pub struct ShadowLamps(pub usize);

impl Default for ShadowLamps {
    fn default() -> Self {
        ShadowLamps(Quality::High.look().shadow_lamps)
    }
}

/// What the screen the window is on can show.
fn list_resolutions(mut game: ResMut<GameRes>, window: Single<Option<&OnMonitor>, With<Window>>, monitors: Query<&Monitor>, mut listed: Local<Option<Entity>>) {
    let Some(on) = window.map(|o| o.0) else { return };
    if *listed == Some(on) {
        return;
    }
    if let Ok(m) = monitors.get(on) {
        *listed = Some(on);
        let modes = m.video_modes.iter().map(|v| v.physical_size.to_array());
        game.0.resolutions = modes.chain([[m.physical_width, m.physical_height]]).collect();
    }
}

fn fit_window(
    game: Res<GameRes>,
    mut window: Single<(&mut Window, Option<&OnMonitor>)>,
    monitors: Query<&Monitor>,
    mut applied: Local<Option<(bool, Option<[u32; 2]>)>>,
) {
    let (window, on) = &mut *window;
    let s = &game.0.settings;
    // while the readout shows, frames don't wait for the screen: at a capped 60 a second nobody can tell a
    // fast graphics card from a slow one
    let mode = if WEB || (s.vsync && !game.0.show_frames) { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync };
    if window.present_mode != mode {
        window.present_mode = mode;
    }
    let want = (s.full_screen, s.resolution);
    if *applied == Some(want) || crate::lookup("size").is_some() {
        return;
    }
    // the first time, a plain window is what is there already
    let first = applied.replace(want).is_none();
    if first && want == (false, None) {
        return;
    }
    if !s.full_screen {
        window.mode = WindowMode::Windowed;
        match s.resolution {
            Some([w, h]) => window.resolution.set_physical_resolution(w, h),
            None => window.resolution.set(WINDOW[0] as f32, WINDOW[1] as f32),
        }
        return;
    }
    let here = MonitorSelection::Current;
    let modes = on.and_then(|o| monitors.get(o.0).ok()).map(|m| m.video_modes.as_slice()).unwrap_or_default();
    // of the modes this size, the fastest
    let fitting = modes.iter().filter(|m| s.resolution == Some(m.physical_size.to_array())).max_by_key(|m| (m.refresh_rate_millihertz, m.bit_depth));
    window.mode = match fitting {
        Some(m) => WindowMode::Fullscreen(here, VideoModeSelection::Specific(*m)),
        None => WindowMode::BorderlessFullscreen(here),
    };
}

fn apply_quality(
    mut commands: Commands,
    game: Res<GameRes>,
    camera: Single<Entity, With<MainCamera>>,
    sun: Single<Entity, With<DirectionalLight>>,
    mut shadows: ResMut<DirectionalLightShadowMap>,
    mut lamps: ResMut<ShadowLamps>,
    mut grass: Query<&mut Visibility, With<Grass>>,
    mut applied: Local<Quality>,
) {
    let quality = game.0.settings.quality;
    // the game starts as High has it
    if WEB || *applied == quality {
        return;
    }
    *applied = quality;
    let l = quality.look();
    shadows.size = l.sun_shadow;
    lamps.0 = l.shadow_lamps;
    commands.entity(*sun).insert(look::sun_rings(l.sun_rings));
    look::air_and_corners(&mut commands.entity(*camera), &l);
    for mut v in &mut grass {
        *v = if l.grass { Visibility::Inherited } else { Visibility::Hidden };
    }
}
