//! Turns keys, the mouse and HUD clicks into one `Input` per frame and runs the game's frame.
//! Which key does what lives here; what it does lives in `autonation_client`.

use autonation_client::menu::Act;
use autonation_client::{Command, Game, Input, Storage, View};
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions};

use crate::look::WEB;
use crate::touch::Pad;
use crate::{GameRes, ParamsRes};

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<UiCommands>().init_resource::<Store>().add_systems(Update, run_frame.in_set(FrameSet).run_if(crate::loading::over)).add_systems(Last, save_on_the_way_out);
    }
}

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct FrameSet;

/// Commands from HUD buttons, handed to the game on the next frame.
#[derive(Resource, Default)]
pub struct UiCommands(pub Vec<Command>);

const KEYS: [(KeyCode, Command); 17] = [
    (KeyCode::Digit1, Command::Slot(1)),
    (KeyCode::Digit2, Command::Slot(2)),
    (KeyCode::Digit3, Command::Slot(3)),
    (KeyCode::Digit4, Command::Slot(4)),
    (KeyCode::Digit5, Command::Slot(5)),
    (KeyCode::Digit6, Command::Slot(6)),
    (KeyCode::Digit7, Command::Slot(7)),
    (KeyCode::Digit8, Command::Slot(8)),
    (KeyCode::Digit9, Command::Slot(9)),
    (KeyCode::Digit0, Command::Slot(10)),
    (KeyCode::KeyR, Command::Rotate),
    (KeyCode::KeyU, Command::Upgrade),
    (KeyCode::KeyT, Command::Automate),
    (KeyCode::KeyY, Command::Rehire),
    (KeyCode::KeyJ, Command::ClearJam),
    (KeyCode::KeyZ, Command::Undo),
    (KeyCode::KeyP, Command::Pause),
];

const MORE_KEYS: [(KeyCode, Command); 14] = [
    (KeyCode::KeyF, Command::ToggleDismantle),
    (KeyCode::Tab, Command::ToggleResearch),
    (KeyCode::Minus, Command::Slower),
    (KeyCode::Equal, Command::Faster),
    (KeyCode::KeyM, Command::ToggleView),
    (KeyCode::KeyX, Command::OtherStorey),
    (KeyCode::KeyH, Command::ToggleKeys),
    (KeyCode::F3, Command::ToggleFrames),
    (KeyCode::KeyK, Command::Save),
    (KeyCode::KeyL, Command::Load),
    (KeyCode::Escape, Command::Close),
    (KeyCode::KeyN, Command::ToggleMute),
    (KeyCode::BracketLeft, Command::Softer),
    (KeyCode::BracketRight, Command::Louder),
];

/// Saves: the browser's local storage on the web, a file in the player's folder (`files`) natively.
#[derive(Resource, Default)]
pub struct Store;

impl Storage for Store {
    fn read(&self, name: &str) -> Option<String> {
        read_key(name)
    }
    fn write(&mut self, name: &str, text: &str) -> bool {
        write_key(name, text)
    }
    fn now(&self) -> u64 {
        seconds_since_1970()
    }
}

#[cfg(target_arch = "wasm32")]
fn seconds_since_1970() -> u64 {
    (js_sys::Date::now() / 1000.0) as u64
}

#[cfg(not(target_arch = "wasm32"))]
fn seconds_since_1970() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[cfg(target_arch = "wasm32")]
fn read_key(key: &str) -> Option<String> {
    web_sys::window()?.local_storage().ok()??.get_item(key).ok()?
}

#[cfg(target_arch = "wasm32")]
fn write_key(key: &str, json: &str) -> bool {
    web_sys::window().and_then(|w| w.local_storage().ok().flatten()).is_some_and(|s| s.set_item(key, json).is_ok())
}

#[cfg(not(target_arch = "wasm32"))]
fn read_key(key: &str) -> Option<String> {
    let name = format!("{key}.json");
    // it used to be kept in the folder the game was started from
    std::fs::read_to_string(crate::files::folder().join(&name)).or_else(|_| std::fs::read_to_string(name)).ok()
}

#[cfg(not(target_arch = "wasm32"))]
fn write_key(key: &str, json: &str) -> bool {
    crate::files::write_whole(&crate::files::folder().join(format!("{key}.json")), json).is_ok()
}

/// The window closes, or the player quits: a company keeps what it did since its last save.
fn save_on_the_way_out(mut exits: MessageReader<AppExit>, mut game: ResMut<GameRes>, mut store: ResMut<Store>) {
    if exits.read().next().is_some() {
        game.0.closing(&mut *store);
    }
}

/// What was typed since the last frame, for a name.
fn typed(strokes: &mut MessageReader<KeyboardInput>) -> Vec<Act> {
    let mut acts = Vec::new();
    for k in strokes.read().filter(|k| k.state.is_pressed()) {
        match &k.logical_key {
            Key::Backspace => acts.push(Act::Erase),
            Key::Enter => acts.push(Act::Accept),
            _ => acts.extend(k.text.iter().flat_map(|t| t.chars()).filter(|c| !c.is_control()).map(Act::Type)),
        }
    }
    acts
}

#[allow(clippy::too_many_arguments)]
fn run_frame(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut strokes: MessageReader<KeyboardInput>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    params: Res<ParamsRes>,
    touches: Res<bevy::input::touch::Touches>,
    window: Single<&Window>,
    mut pad: ResMut<Pad>,
    mut cursor: Single<&mut CursorOptions>,
    mut ui: ResMut<UiCommands>,
    mut store: ResMut<Store>,
    mut game: ResMut<GameRes>,
    mut exit: MessageWriter<AppExit>,
    #[cfg(not(target_arch = "wasm32"))] soak: Option<ResMut<crate::soak::Soaking>>,
) {
    let g: &mut Game = &mut game.0;
    // a soak test plays by itself
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(mut soak) = soak {
        let shown = autonation_client::hud::hud(g, false);
        let input = soak.player.play(g, &shown, time.delta_secs());
        g.frame(&input, &mut *store);
        return;
    }
    let mut commands: Vec<Command> = ui.0.drain(..).collect();
    let recording = params.0.recording();
    let written = typed(&mut strokes);
    if g.menu.as_ref().is_some_and(|m| m.typing()) {
        commands.extend(written.into_iter().map(Command::Menu));
        if keys.just_pressed(KeyCode::Escape) {
            commands.push(Command::Close);
        }
    } else if !recording {
        for (k, c) in KEYS.iter().chain(MORE_KEYS.iter()) {
            if keys.just_pressed(*k) {
                commands.push(c.clone());
            }
        }
        // Q and E turn the map view, so they do this only on foot.
        if g.view == View::Walk {
            for (k, c) in [(KeyCode::KeyQ, Command::ToggleBuildMenu), (KeyCode::KeyE, Command::Interact)] {
                if keys.just_pressed(k) {
                    commands.push(c);
                }
            }
        }
    }

    // Touch: the client decides what each finger does.
    let screen = Vec2::new(window.width(), window.height());
    let open = g.covered();
    let fingers = if recording { Vec::new() } else { crate::touch::read(&touches) };
    let tf = pad.pad.update(time.delta_secs(), &fingers, screen, g.view, open);
    pad.scroll = tf.scroll;
    let touch = pad.pad.active;
    g.touch = touch;

    // The mouse is captured while walking with no window open; a click captures it again.
    // A touch device has no pointer to capture.
    let wants_lock = g.view == View::Walk && !open && !recording && !touch;
    let mut just_grabbed = false;
    let let_go = WEB && keys.just_pressed(KeyCode::Escape);
    if !wants_lock || let_go {
        if cursor.grab_mode != CursorGrabMode::None {
            cursor.grab_mode = CursorGrabMode::None;
            cursor.visible = true;
        }
    } else if mouse.just_pressed(MouseButton::Left) && cursor.grab_mode == CursorGrabMode::None {
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
        just_grabbed = true;
    }
    let locked = cursor.grab_mode != CursorGrabMode::None && !just_grabbed;

    let axis = |pos: &[KeyCode], neg: &[KeyCode]| {
        let p = pos.iter().any(|k| keys.pressed(*k)) as i32 as f32;
        let n = neg.iter().any(|k| keys.pressed(*k)) as i32 as f32;
        p - n
    };
    let wish = if recording {
        Vec2::ZERO
    } else {
        Vec2::new(
            axis(&[KeyCode::KeyD, KeyCode::ArrowRight], &[KeyCode::KeyA, KeyCode::ArrowLeft]),
            axis(&[KeyCode::KeyW, KeyCode::ArrowUp], &[KeyCode::KeyS, KeyCode::ArrowDown]),
        )
    };
    let overhead = g.view == View::Overhead && !recording;
    let mut input = Input {
        dt: time.delta_secs(),
        mouse: motion.delta,
        wish,
        sprint: keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight),
        jump: keys.just_pressed(KeyCode::Space),
        turn: if overhead { axis(&[KeyCode::KeyQ], &[KeyCode::KeyE]) } else { 0.0 },
        wheel: if recording { 0.0 } else { scroll.delta.y },
        primary_held: locked && mouse.pressed(MouseButton::Left),
        primary_pressed: locked && mouse.just_pressed(MouseButton::Left),
        secondary_pressed: locked && mouse.just_pressed(MouseButton::Right),
        pointer_locked: locked,
        commands,
    };
    pad.pad.apply(&tf, g.view, open, &mut input);
    g.frame(&input, &mut *store);
    if g.quit {
        exit.write(AppExit::Success);
    }
    if g.covered() && cursor.grab_mode != CursorGrabMode::None {
        cursor.grab_mode = CursorGrabMode::None;
        cursor.visible = true;
    }
    // Closing a window hands the mouse back to the game, so the next click builds. Not after Esc in a
    // browser: there that key means "let go of the mouse".
    if open && !g.covered() && g.view == View::Walk && !touch && !let_go {
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
    }
}
