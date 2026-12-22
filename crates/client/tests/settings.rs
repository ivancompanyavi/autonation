//! The settings and the player's keys, headless: what is kept, what each dial does, and that the keys and
//! the hints on screen follow a change.

use autonation_client::hud::{Button, Tone, hud};
use autonation_client::keys::{Bind, Key, Keys};
use autonation_client::menu::{Act, Block, KeyRow, Page};
use autonation_client::saves::Memory;
use autonation_client::settings::{Dial, FILE, Quality, Settings, Tab, WINDOW};
use autonation_client::sound::{Cue, mix};
use autonation_client::{Command, Game, Input, Start, View};
use glam::Vec2;

fn codes(keys: &[&str]) -> Vec<String> {
    keys.iter().map(|k| k.to_string()).collect()
}

fn act(g: &mut Game, disk: &mut Memory, commands: Vec<Command>) {
    g.frame(&Input { dt: 0.05, commands, ..Input::default() }, disk);
}

/// Press a key and let the game do what it means.
fn tap(g: &mut Game, disk: &mut Memory, code: &str) -> Vec<Command> {
    let meant = g.read_keys(&codes(&[code]), &codes(&[code])).commands;
    act(g, disk, meant.clone());
    meant
}

fn open(g: &mut Game, disk: &mut Memory, tab: Tab) {
    act(g, disk, vec![Command::OpenMenu, Command::Menu(Act::Open(Page::Settings(tab)))]);
}

fn row(g: &mut Game, does: &str) -> KeyRow {
    let s = hud(g, false).menu.expect("a menu");
    let columns = s.blocks.into_iter().find_map(|b| if let Block::Keys(c) = b { Some(c) } else { None }).expect("the keys");
    columns.into_iter().flat_map(|c| c.rows).find(|r| r.does == does).unwrap_or_else(|| panic!("no {does}"))
}

fn says(g: &mut Game) -> (String, Tone) {
    let s = hud(g, false).menu.expect("a menu");
    s.blocks.into_iter().find_map(|b| if let Block::Say(t, tone) = b { Some((t, tone)) } else { None }).expect("a line")
}

/// Every hint of a key on screen, with what it does.
fn hints(g: &mut Game) -> Vec<(Vec<String>, String)> {
    hud(g, false).keys.into_iter().flat_map(|k| k.hints).map(|h| (h.keys, h.does.to_string())).collect()
}

// ---------------------------------------------------------------- the file

#[test]
fn the_settings_come_back() {
    let mut disk = Memory::default();
    let mut s = Settings { full_screen: true, resolution: Some([1920, 1080]), quality: Quality::Low, fov: 90, invert: true, ..Settings::default() };
    s.sound.machines = 2;
    s.keys.set(Bind::Jump, Key::named("KeyV"));
    s.keys.set(Bind::Load, None);
    s.write(&mut disk);
    assert_eq!(Settings::read(&disk), s);
    assert_eq!(Settings::read(&Memory::default()), Settings::default());
}

#[test]
fn the_file_of_the_first_versions_still_counts() {
    let mut disk = Memory::default();
    disk.files.insert(FILE.into(), r#"{"volume":3,"muted":true}"#.into());
    let s = Settings::read(&disk);
    assert_eq!((s.sound.volume, s.sound.muted), (3, true));
    assert_eq!((s.fov, s.quality, s.sound.effects), (70, Quality::High, Settings::default().sound.effects));
}

#[test]
fn one_wrong_value_does_not_lose_the_rest() {
    let mut disk = Memory::default();
    let text = r#"{"quality":"ultra","fov":900,"mouse":-4,"effects":200,"invert":true,"somethingNew":[1],
        "keys":{"Jump":"KeyV","Teleport":"KeyT","Run":"NoSuchKey","Load":null}}"#;
    disk.files.insert(FILE.into(), text.into());
    let s = Settings::read(&disk);
    assert_eq!((s.quality, s.fov, s.mouse, s.invert), (Quality::High, 100, 100, true));
    assert_eq!(s.sound.effects, autonation_client::sound::MAX_VOLUME);
    assert_eq!(s.keys.of(Bind::Jump), Key::named("KeyV"));
    assert_eq!(s.keys.of(Bind::Run), Some(Bind::Run.usual()));
    assert_eq!(s.keys.of(Bind::Load), None);
}

#[test]
fn settings_are_kept_apart_from_the_saves() {
    let mut disk = Memory::default();
    let mut g = Game::new(Start::Tutorial(1));
    open(&mut g, &mut disk, Tab::Display);
    act(&mut g, &mut disk, vec![Command::Menu(Act::Set(Dial::Fov, 1))]);
    assert_eq!(disk.files.keys().collect::<Vec<_>>(), [FILE]);
    // and hold for the next company
    act(&mut g, &mut disk, vec![Command::Menu(Act::Start(Start::Sandbox(2)))]);
    assert_eq!(g.settings.fov, 75);
}

// ---------------------------------------------------------------- the dials

#[test]
fn every_dial_turns_back_to_where_it_was_and_stops_at_its_ends() {
    let screen = [[1920, 1080], [2560, 1440], [800, 600]];
    for d in Tab::ALL.into_iter().flat_map(|t| t.dials(true)) {
        let mut s = Settings::default();
        let before = d.read(&s, &screen);
        assert!(!before.label.is_empty() && !before.value.is_empty());
        if before.ends.0 {
            d.turn(&mut s, -1, &screen);
            assert_ne!(d.read(&s, &screen).value, before.value, "{d:?}");
            d.turn(&mut s, 1, &screen);
            assert_eq!(d.read(&s, &screen), before, "{d:?}");
        }
        if before.switch.is_none() {
            for by in [-1, 1] {
                (0..50).for_each(|_| d.turn(&mut s, by, &screen));
                let r = d.read(&s, &screen);
                assert_eq!(r.ends, (by > 0, by < 0), "{d:?}");
                assert!(r.share.is_none_or(|x| x == if by > 0 { 1.0 } else { 0.0 }), "{d:?}");
            }
        }
        d.reset(&mut s);
        assert_eq!(s, Settings::default(), "{d:?}");
    }
}

#[test]
fn the_resolutions_are_the_ones_the_screen_has() {
    let screen = [[2560, 1440], [1920, 1080], [1920, 1080], [800, 600]];
    let all = |full: bool| {
        let mut s = Settings { full_screen: full, ..Settings::default() };
        let mut seen = vec![Dial::Resolution.read(&s, &screen).value];
        while Dial::Resolution.read(&s, &screen).ends.1 {
            Dial::Resolution.turn(&mut s, 1, &screen);
            seen.push(Dial::Resolution.read(&s, &screen).value);
        }
        seen
    };
    let window = format!("{} x {}", WINDOW[0], WINDOW[1]);
    assert_eq!(all(false), [window.as_str(), "1920 x 1080", "2560 x 1440"]);
    assert_eq!(all(true), ["The screen's own", window.as_str(), "1920 x 1080", "2560 x 1440"]);
}

#[test]
fn a_lower_quality_never_asks_for_more() {
    let [low, medium, high] = [Quality::Low, Quality::Medium, Quality::High].map(Quality::look);
    for (a, b) in [(low, medium), (medium, high)] {
        assert!(a.sun_shadow <= b.sun_shadow && a.sun_rings <= b.sun_rings && a.shadow_lamps <= b.shadow_lamps);
        assert!(a.corner_shade <= b.corner_shade && a.light_shafts <= b.light_shafts && a.grass <= b.grass);
        assert_ne!(a, b);
    }
}

#[test]
fn a_browser_is_not_offered_what_it_decides_itself() {
    let shown = Tab::Display.dials(false);
    assert!(!shown.contains(&Dial::FullScreen) && !shown.contains(&Dial::Quality) && shown.contains(&Dial::Fov));
}

#[test]
fn the_mouse_turns_as_fast_and_as_upright_as_it_is_told() {
    let turned = |mouse: u32, invert: bool| {
        let mut g = Game::new(Start::Sandbox(1));
        (g.settings.mouse, g.settings.invert) = (mouse, invert);
        let before = (g.player.yaw, g.player.pitch);
        g.frame(&Input { dt: 0.05, pointer_locked: true, mouse: Vec2::new(40.0, 20.0), ..Input::default() }, &mut Memory::default());
        (g.player.yaw - before.0, g.player.pitch - before.1)
    };
    let (usual, fast, upside_down) = (turned(100, false), turned(200, false), turned(100, true));
    assert!(usual.0 != 0.0 && usual.1 != 0.0);
    assert!((fast.0 - 2.0 * usual.0).abs() < 1e-4 && (fast.1 - 2.0 * usual.1).abs() < 1e-4);
    assert!((upside_down.0 - usual.0).abs() < 1e-6 && (upside_down.1 + usual.1).abs() < 1e-4);
}

#[test]
fn each_volume_turns_down_its_own_sounds() {
    let mut g = Game::new(Start::SeriesA);
    g.sim.run(400);
    let full = mix(&mut g);
    assert!(!full.beds.is_empty());
    g.settings.sound.effects = 0;
    let quiet = mix(&mut g);
    assert_eq!((quiet.effects, quiet.master), (0.0, full.master));
    g.settings.sound.ambience = 0;
    assert!(mix(&mut g).beds.iter().all(|b| b.gain == 0.0));
}

// ---------------------------------------------------------------- the keys

#[test]
fn the_usual_keys_have_no_conflicts() {
    let keys = Keys::default();
    for &b in Bind::ALL {
        assert!(Key::named(b.usual().0).is_some(), "{b:?} has a key nobody can press");
        assert_eq!(keys.conflicts(b), [], "{b:?}");
    }
    assert!(!keys.changed());
}

#[test]
fn a_key_is_changed_by_pressing_the_new_one() {
    let mut disk = Memory::default();
    let mut g = Game::new(Start::Sandbox(1));
    open(&mut g, &mut disk, Tab::Controls);
    let Command::Menu(listen) = row(&mut g, "Build menu").command else { panic!() };
    act(&mut g, &mut disk, vec![Command::Menu(listen)]);
    assert!(row(&mut g, "Build menu").listening);
    assert!(says(&mut g).0.contains("Press the new key"));

    // the key that is pressed does nothing else, not even its own job
    let muted = g.settings.sound.muted;
    tap(&mut g, &mut disk, "KeyV");
    assert_eq!(row(&mut g, "Build menu").cap, "V");
    assert_eq!(g.settings.sound.muted, muted);
    assert_eq!(Settings::read(&disk).keys.of(Bind::BuildMenu), Key::named("KeyV"));

    tap(&mut g, &mut disk, "Escape");
    tap(&mut g, &mut disk, "Escape");
    assert!(g.menu.is_none(), "Esc goes back, then resumes");
    assert_eq!(tap(&mut g, &mut disk, "KeyQ"), []);
    assert_eq!(tap(&mut g, &mut disk, "KeyV"), [Command::ToggleBuildMenu]);
}

#[test]
fn esc_keeps_the_old_key_and_delete_takes_it_away() {
    let mut disk = Memory::default();
    let mut g = Game::new(Start::Sandbox(1));
    open(&mut g, &mut disk, Tab::Controls);
    act(&mut g, &mut disk, vec![Command::Menu(Act::Listen(Bind::Load))]);
    tap(&mut g, &mut disk, "Escape");
    assert_eq!((row(&mut g, "Load").cap.as_str(), row(&mut g, "Load").listening), ("L", false));
    act(&mut g, &mut disk, vec![Command::Menu(Act::Listen(Bind::Load))]);
    // a key without a name is not taken: it goes on waiting
    tap(&mut g, &mut disk, "MediaPlayPause");
    assert!(row(&mut g, "Load").listening);
    tap(&mut g, &mut disk, "Delete");
    assert_eq!(row(&mut g, "Load").cap, "none");
    act(&mut g, &mut disk, vec![Command::Menu(Act::Reset(Tab::Controls))]);
    assert_eq!(row(&mut g, "Load").cap, "L");
}

#[test]
fn two_actions_on_one_key_are_shown_on_both() {
    let mut disk = Memory::default();
    let mut g = Game::new(Start::Sandbox(1));
    open(&mut g, &mut disk, Tab::Controls);
    assert_eq!(says(&mut g).1, Tone::Plain);
    act(&mut g, &mut disk, vec![Command::Menu(Act::Listen(Bind::Undo))]);
    tap(&mut g, &mut disk, "KeyU");
    assert_eq!(row(&mut g, "Undo").note, "also Upgrade");
    assert_eq!(row(&mut g, "Upgrade").note, "also Undo");
    assert_eq!(says(&mut g).1, Tone::Bad);
    // on foot and on the map are never at the same time: Q does both without a conflict
    assert_eq!(row(&mut g, "Build menu").note, "");
}

#[test]
fn the_hints_on_screen_follow_the_keys() {
    let mut g = Game::new(Start::Sandbox(1));
    act(&mut g, &mut Memory::default(), vec![]);
    let of = |g: &mut Game, key: &str| hints(g).into_iter().find(|h| h.0.iter().any(|k| k == key)).map(|h| h.1);
    let does = of(&mut g, "Q").expect("the build menu's key is always there");
    g.settings.keys.set(Bind::BuildMenu, Key::named("F8"));
    assert_eq!(of(&mut g, "Q"), None);
    assert_eq!(of(&mut g, "F8"), Some(does));
}

#[test]
fn arrows_walk_until_they_get_another_job() {
    let held = |keys: &Keys, code: &str, view| keys.read(&[Key::named(code).unwrap()], &[], view);
    let mut keys = Keys::default();
    assert_eq!(held(&keys, "ArrowUp", View::Walk).wish, Vec2::new(0.0, 1.0));
    assert_eq!(held(&keys, "KeyA", View::Walk).wish, Vec2::new(-1.0, 0.0));
    assert!(held(&keys, "ShiftRight", View::Walk).sprint);
    keys.set(Bind::Jump, Key::named("ArrowUp"));
    assert_eq!(held(&keys, "ArrowUp", View::Walk).wish, Vec2::ZERO);
    // on the map nobody jumps, so there it still moves
    assert_eq!(held(&keys, "ArrowUp", View::Overhead).wish, Vec2::new(0.0, 1.0));
    assert_eq!(held(&keys, "KeyQ", View::Overhead).turn, 1.0);
    assert_eq!(held(&keys, "KeyQ", View::Walk).turn, 0.0);
}

#[test]
fn turning_a_volume_can_be_heard() {
    let mut disk = Memory::default();
    let mut g = Game::new(Start::Sandbox(1));
    open(&mut g, &mut disk, Tab::Sound);
    act(&mut g, &mut disk, vec![Command::Menu(Act::Set(Dial::Effects, -1))]);
    assert!(g.sound.cues.iter().any(|c| c.cue == Cue::Pick));
}

#[test]
fn every_page_leads_to_the_others() {
    let mut disk = Memory::default();
    let mut g = Game::new(Start::Sandbox(1));
    open(&mut g, &mut disk, Tab::Sound);
    for tab in Tab::shown(true) {
        act(&mut g, &mut disk, vec![Command::Menu(Act::Turn(tab))]);
        let s = hud(&mut g, false).menu.unwrap();
        let labels: Vec<Button> = s.blocks.into_iter().flat_map(|b| if let Block::Buttons(s) = b { s.buttons } else { Vec::new() }).collect();
        assert!(Tab::shown(true).iter().all(|t| labels.iter().any(|b| b.label == t.title())), "{tab:?}");
    }
}
