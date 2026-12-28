//! The opening: what plays, in which order, what it waits for, and that the game begins where it should after it.

use std::path::Path;

use autonation_client::cinema::{self, HELLO, Monitor, Page, SCREEN, SHOTS, Set};
use autonation_client::game::{Command, Game, Input, Start};
use autonation_client::hud::{Hud, hud};
use autonation_client::menu::Act;
use autonation_client::saves::{NAMES, Storage};
use autonation_client::{room, row};
use glam::{Vec2, Vec3};
use serde_json::Value;

#[derive(Default)]
struct Shelf(std::collections::HashMap<String, String>);

impl Storage for Shelf {
    fn read(&self, name: &str) -> Option<String> {
        self.0.get(name).cloned()
    }
    fn write(&mut self, name: &str, text: &str) -> bool {
        self.0.insert(name.into(), text.into());
        true
    }
    fn now(&self) -> u64 {
        1_800_000_000
    }
}

const FRAME: f32 = 1.0 / 30.0;

fn pass(g: &mut Game, input: Input) -> Hud {
    g.frame(&Input { dt: FRAME, aspect: 16.0 / 9.0, ..input }, &mut Shelf::default());
    hud(g, false)
}

fn press(g: &mut Game, c: Command) -> Hud {
    pass(g, Input { commands: vec![c], ..Input::default() })
}

fn new_company() -> Game {
    let mut g = Game::title();
    press(&mut g, Command::Menu(Act::Start(Start::Tutorial(3))));
    g
}

fn name(g: &Game) -> Option<&'static str> {
    g.scene.as_ref().map(|s| s.shot().name)
}

/// Let it run until it waits or ends: the shots it showed.
fn watch(g: &mut Game) -> Vec<&'static str> {
    let mut seen = vec![];
    for _ in 0..200 * 30 {
        let Some(s) = &g.scene else { break };
        if seen.last() != Some(&s.shot().name) {
            seen.push(s.shot().name);
        }
        if s.waits() {
            break;
        }
        pass(g, Input::default());
    }
    seen
}

#[test]
fn it_plays_before_a_new_company_and_only_the_player_starts_aurora() {
    let mut g = new_company();
    assert!(g.menu.is_none() && g.covered());
    let first = watch(&mut g);
    assert_eq!(first, SHOTS[..7].iter().map(|s| s.name).collect::<Vec<_>>());
    // as long as it takes
    for _ in 0..600 {
        let h = pass(&mut g, Input::default());
        assert!(h.cinema.is_some_and(|c| c.press.is_some_and(|p| p.keys == ["E"])));
    }
    assert_eq!(name(&g), Some("opening-choice"));
    press(&mut g, Command::Interact);
    assert_eq!(name(&g), Some("opening-hello"));
    let rest = watch(&mut g);
    assert_eq!(rest, SHOTS[7..].iter().filter(|s| s.name != "opening-row" || row::OPEN).map(|s| s.name).collect::<Vec<_>>());
    // then the game, untouched, from where it always began
    assert!(g.scene.is_none() && !g.covered());
    assert_eq!(g.sim.state().tick, 0);
    assert_eq!((g.player.feet, g.player.yaw, g.player.pitch), room::WELCOME);
    let h = pass(&mut g, Input::default());
    assert!(h.cinema.is_none() && h.objectives.is_some() && h.notice.is_some());
}

#[test]
fn nothing_but_the_key_or_a_click_goes_on_at_the_choice() {
    for (input, goes) in [
        (Input { commands: vec![Command::ToggleBuildMenu], ..Input::default() }, false),
        (Input { primary_pressed: true, ..Input::default() }, true),
        (Input { commands: vec![Command::Interact], ..Input::default() }, true),
    ] {
        let mut g = new_company();
        // before that, the same keys do nothing
        pass(&mut g, input.clone());
        assert_eq!(name(&g), Some(SHOTS[0].name));
        watch(&mut g);
        pass(&mut g, input);
        assert_eq!(name(&g) == Some("opening-hello"), goes);
        assert!(g.panel.is_none());
    }
}

#[test]
fn it_can_be_skipped_at_any_moment() {
    for seconds in [0.0, 3.0, 30.0, 60.0] {
        for skip in [Command::Close, Command::SkipScene] {
            let mut g = new_company();
            for _ in 0..(seconds / FRAME) as usize {
                pass(&mut g, Input::default());
            }
            press(&mut g, skip);
            assert!(g.scene.is_none() && g.menu.is_none(), "after {seconds} s");
            assert_eq!((g.player.feet, g.player.yaw, g.player.pitch), room::WELCOME);
        }
    }
}

#[test]
fn from_the_title_it_can_be_seen_again_and_leads_back_there() {
    let mut g = Game::title();
    press(&mut g, Command::Menu(Act::Opening));
    assert_eq!(name(&g), Some(SHOTS[0].name));
    assert!(g.company.ready_made, "nobody plays that company, so nothing of it is saved");
    press(&mut g, Command::Close);
    assert!(g.scene.is_none() && g.at_title());
    // in a game it would throw that away, so there it does nothing
    let mut g = Game::new(Start::Tutorial(1));
    press(&mut g, Command::Menu(Act::Opening));
    assert!(g.scene.is_none());
    // the other games begin at once
    let mut g = Game::title();
    press(&mut g, Command::Menu(Act::Start(Start::Sandbox(1))));
    assert!(g.scene.is_none() && g.menu.is_none());
}

/// Fifteen characters a second is what subtitles are made for; ours are slower.
#[test]
fn there_is_time_to_read_everything() {
    let slow = 15.0;
    for s in &SHOTS {
        let mut last = 0.0;
        for l in s.lines {
            assert!(l.from >= last && l.to <= s.lasts, "{}: '{}' at the wrong time", s.name, l.text);
            assert!(l.text.chars().count() as f32 / (l.to - l.from) < slow, "{}: '{}' is gone too soon", s.name, l.text);
            last = l.to;
        }
        for (at, _) in s.cues {
            assert!((0.0..=s.lasts).contains(at), "{}", s.name);
        }
    }
    let mut g = Game::new(Start::Tutorial(1));
    assert!(g.hold_opening("opening-readme"));
    let Some((_, Page::Text { body, .. })) = hud(&mut g, false).cinema.unwrap().monitor else { panic!("no README") };
    let lasts = SHOTS.iter().find(|s| s.monitor == Some(Monitor::Readme)).unwrap().lasts;
    assert!(body.chars().count() as f32 / lasts < 30.0, "silent reading of a page: {} characters in {lasts} s", body.chars().count());
    let all: f32 = SHOTS.iter().map(|s| s.lasts).sum();
    assert!((75.0..105.0).contains(&all), "a minute and a half, not {all} s");
}

#[test]
fn aurora_says_hello_to_the_last_letter() {
    let mut g = new_company();
    watch(&mut g);
    press(&mut g, Command::Interact);
    let mut said = String::new();
    while name(&g) == Some("opening-hello") {
        if let Some((_, Page::Say(s))) = pass(&mut g, Input::default()).cinema.and_then(|c| c.monitor) {
            said = s;
        }
    }
    assert_eq!(said, HELLO);
}

/// The camera never stands in a wall, and what it looks at is there.
#[test]
fn the_camera_keeps_to_where_one_can_see() {
    let mut g = Game::new(Start::Tutorial(1));
    let (lo, hi) = cinema::OFFICE_ROOM;
    for s in &SHOTS {
        assert!(g.hold_opening(s.name));
        let (eye, turn) = g.camera();
        assert!(eye.is_finite() && (turn.length() - 1.0).abs() < 1e-3, "{}", s.name);
        // no roll
        assert!((turn * Vec3::X).y.abs() < 1e-3, "{}", s.name);
        let near = (cinema::in_office((lo + hi) / 2.0) - eye).length() < 12.0;
        assert_eq!(near, s.set == Set::Office, "{}", s.name);
    }
}

fn gltf(file: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../game3d/assets").join(file);
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))).unwrap()
}

fn moving(file: &str) -> Vec<String> {
    let doc = gltf(file);
    doc["nodes"].as_array().unwrap().iter().filter_map(|n| n["name"].as_str()).filter(|n| n.starts_with("move_")).map(str::to_string).collect()
}

#[test]
fn the_sign_has_every_name_and_shows_one() {
    let parts = moving(cinema::SIGN);
    assert_eq!(parts.len(), NAMES.len() + 1);
    let mut g = Game::new(Start::Tutorial(1));
    for (company, k) in NAMES.iter().enumerate().map(|(k, n)| (*n, k)).chain([("Something of my own", NAMES.len())]) {
        g.company.name = company.into();
        let shown: Vec<_> = parts.iter().filter(|p| cinema::pose(p, &g).shown).collect();
        assert_eq!(shown, [&format!("move_name_{k}")], "{company}");
    }
}

#[test]
fn the_laptops_move_as_they_are_told() {
    let mut parts = moving(cinema::LAPTOPS);
    parts.sort();
    assert_eq!(parts, ["move_bar_1", "move_bar_2", "move_frame", "move_open", "move_shut"]);
    let mut g = Game::new(Start::Tutorial(1));
    let shown = |g: &Game, p: &str| cinema::pose(p, g).shown;
    g.hold_opening("opening-note");
    assert!(shown(&g, "move_shut") && !shown(&g, "move_open"));
    let bar = cinema::pose("move_bar_1", &g).width;
    g.hold_opening("opening-hello");
    assert!(!shown(&g, "move_shut") && shown(&g, "move_open"));
    assert!((bar..1.0).contains(&cinema::pose("move_bar_1", &g).width));
}

/// The picture of the screen lies on the model's screen: the camera is right before it.
#[test]
fn the_third_laptops_screen_fills_the_picture() {
    for aspect in [16.0 / 9.0, 21.0 / 9.0, 4.0 / 3.0, 0.5] {
        let mut g = Game::new(Start::Tutorial(1));
        g.hold_opening("opening-folder");
        g.frame(&Input { dt: FRAME, aspect, ..Input::default() }, &mut Shelf::default());
        let (eye, turn) = g.camera();
        let share = hud(&mut g, false).cinema.unwrap().monitor.unwrap().0;
        assert!(share <= 1.0 - 2.0 * cinema::BARS && share * SCREEN.x / SCREEN.y <= aspect, "it fits at {aspect}");
        // the screen's corners, from where `lid` in opening.py puts them
        let lean = 14f32.to_radians();
        let middle = Vec3::new(0.62, 0.74 + 0.018 + 0.118 * lean.cos(), 1.28 - 0.12 - 0.118 * lean.sin());
        let up = Vec3::new(0.0, lean.cos(), -lean.sin());
        for (sx, sy) in [(-1.0, -1.0), (1.0, 1.0)] {
            let corner = middle + Vec3::X * sx * SCREEN.x / 2.0 + up * sy * SCREEN.y / 2.0;
            let to = turn.inverse() * (cinema::in_office(corner) - eye);
            let half = (g.fov().to_radians() / 2.0).tan();
            let at = Vec2::new(to.x / -to.z / half / aspect, to.y / -to.z / half);
            let wanted = Vec2::new(sx * share * SCREEN.x / SCREEN.y / aspect, sy * share);
            assert!(at.distance(wanted) < 0.01, "at {aspect}: {at} is not {wanted}");
        }
    }
}
