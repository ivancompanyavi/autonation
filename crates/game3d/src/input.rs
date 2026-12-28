//! Turns keys, the mouse and HUD clicks into one `Input` per frame and runs the game's frame.
//! Which key does what, and what that is, lives in `autonation_client` (`keys`, `game`).

use autonation_client::keys::Meant;
use autonation_client::menu::Act;
use autonation_client::{Command, Game, Input, Storage, View};
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions};

use crate::look::WEB;
use crate::touch::Pad;
use crate::{GameRes, ParamsRes};

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<UiCommands>().init_resource::<Store>().add_systems(Startup, take_up_settings).add_systems(Update, run_frame.in_set(FrameSet).run_if(crate::loading::over)).add_systems(Last, save_on_the_way_out);
    }
}

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct FrameSet;

/// Commands from HUD buttons, handed to the game on the next frame.
#[derive(Resource, Default)]
pub struct UiCommands(pub Vec<Command>);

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

/// Pictures are taken with the settings the game comes with.
fn take_up_settings(mut game: ResMut<GameRes>, params: Res<ParamsRes>, store: Res<Store>) {
    // pictures and soak tests always play with the settings the game comes with
    if params.0.capture.is_none() && crate::lookup("soak").is_none() {
        game.0.load_settings(&*store);
    }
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
    (window, buttons): (Single<&Window>, Query<&Hovered>),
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
    // which key does what is the client's business
    let codes = |keys: &mut dyn Iterator<Item = &KeyCode>| keys.map(|k| format!("{k:?}")).collect::<Vec<_>>();
    let written = typed(&mut strokes);
    let meant = if recording { Meant::default() } else { g.read_keys(&codes(&mut keys.get_pressed()), &codes(&mut keys.get_just_pressed())) };
    commands.extend(meant.commands);
    if g.menu.as_ref().is_some_and(|m| m.typing()) {
        commands.extend(written.into_iter().map(Command::Menu));
    }

    // Touch: the client decides what each finger does.
    let screen = Vec2::new(window.width(), window.height());
    let open = g.covered();
    let playing = g.scene.is_some();
    let fingers = if recording || playing { Vec::new() } else { crate::touch::read(&touches) };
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

    let mut input = Input {
        dt: time.delta_secs(),
        mouse: motion.delta,
        wish: meant.wish,
        sprint: meant.sprint,
        jump: meant.jump,
        turn: meant.turn,
        wheel: if recording { 0.0 } else { scroll.delta.y },
        primary_held: locked && mouse.pressed(MouseButton::Left),
        primary_pressed: locked && mouse.just_pressed(MouseButton::Left),
        secondary_pressed: locked && mouse.just_pressed(MouseButton::Right),
        pointer_locked: locked,
        pointer: None,
        aspect: screen.x / screen.y.max(1.0),
        commands,
    };
    // The opening has a pointer of its own, and any click or tap is the key it asks for.
    if playing && !recording {
        input.primary_pressed = mouse.just_pressed(MouseButton::Left) || touches.any_just_pressed();
    }
    // On the map the pointer is free, and points at the ground for the drone, unless it is over a button.
    if g.view == View::Overhead && !open && !recording && !touch && !buttons.iter().any(|b| b.get()) {
        input.pointer = window.cursor_position().map(|at| ((at / screen * 2.0 - 1.0) * Vec2::new(1.0, -1.0), screen.x / screen.y));
        input.primary_held = mouse.pressed(MouseButton::Left);
        input.primary_pressed = mouse.just_pressed(MouseButton::Left);
        input.secondary_pressed = mouse.just_pressed(MouseButton::Right);
    }
    pad.pad.apply(&tf, g.view, open, &mut input);
    g.frame(&input, &mut *store);
    if g.quit {
        exit.write(AppExit::Success);
    }
    if g.covered() && cursor.grab_mode != CursorGrabMode::None {
        cursor.grab_mode = CursorGrabMode::None;
        cursor.visible = true;
    }
    if playing != g.scene.is_some() || playing && cursor.visible {
        cursor.visible = g.scene.is_none();
    }
    // Closing a window hands the mouse back to the game, so the next click builds. Not after Esc in a
    // browser: there that key means "let go of the mouse".
    if open && !g.covered() && g.view == View::Walk && !touch && !let_go {
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
    }
}
