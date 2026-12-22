//! Touch controls, headless: the stick walks, a drag looks, a tap or the Build button builds, and
//! the buttons fit on a phone.

use autonation_client::models::CELL;
use autonation_client::touch::{Button, HOTBAR_ROOM, Phase, TOP_ROOM, Touch, TouchPad};
use autonation_client::{Game, Input, Panel, Start, Storage, View};
use autonation_sim::{EntityType, Layer, MachineType};
use glam::{Vec2, Vec3};

const PHONE: Vec2 = Vec2::new(800.0, 380.0);

#[derive(Default)]
struct Memory;

impl Storage for Memory {
    fn read(&self) -> Option<String> {
        None
    }
    fn write(&mut self, _: &str) -> bool {
        true
    }
}

/// One frame with these touches, the way the adapter runs it.
fn frame(g: &mut Game, pad: &mut TouchPad, touches: &[Touch]) {
    let open = g.panel.is_some();
    let f = pad.update(0.05, touches, PHONE, g.view, open);
    let mut input = Input { dt: 0.05, ..Input::default() };
    pad.apply(&f, g.view, open, &mut input);
    g.touch = pad.active;
    g.frame(&input, &mut Memory);
}

fn t(id: u64, phase: Phase, x: f32, y: f32) -> Touch {
    Touch { id, phase, pos: Vec2::new(x, y) }
}

fn press(g: &mut Game, pad: &mut TouchPad, label: &str) {
    let b = TouchPad::layout(PHONE, g.view, g.panel.is_some()).into_iter().find(|b| b.label == label).expect(label);
    frame(g, pad, &[t(9, Phase::Start, b.centre.x, b.centre.y)]);
    frame(g, pad, &[t(9, Phase::End, b.centre.x, b.centre.y)]);
}

fn stand(g: &mut Game, x: f32, y: f32) {
    g.player.feet = Vec3::new(x * CELL, 0.0, y * CELL);
    g.player.yaw = 0.0;
    g.player.pitch = -0.35;
}

#[test]
fn buttons_fit_on_a_phone_and_on_a_desktop_without_overlapping() {
    for screen in [PHONE, Vec2::new(1280.0, 720.0), Vec2::new(390.0, 844.0)] {
        for (view, open) in [(View::Walk, false), (View::Overhead, false), (View::Walk, true)] {
            let bs = TouchPad::layout(screen, view, open);
            for b in &bs {
                assert!(b.centre.x - b.radius >= 0.0 && b.centre.x + b.radius <= screen.x, "{} off {screen}", b.label);
                assert!(b.centre.y - b.radius >= TOP_ROOM && b.centre.y + b.radius <= screen.y - HOTBAR_ROOM, "{} off {screen}", b.label);
                // the move stick's side stays free
                assert!(b.centre.x > screen.x * 0.4, "{} on the stick side", b.label);
            }
            for (i, a) in bs.iter().enumerate() {
                for b in &bs[i + 1..] {
                    assert!(a.centre.distance(b.centre) >= a.radius + b.radius, "{} overlaps {}", a.label, b.label);
                }
            }
        }
    }
}

#[test]
fn the_left_thumb_walks_and_a_drag_on_the_right_looks() {
    let mut g = Game::new(Start::Sandbox(3));
    let mut pad = TouchPad::default();
    stand(&mut g, 30.5, 30.5);
    let z = g.player.feet.z;
    frame(&mut g, &mut pad, &[t(1, Phase::Start, 120.0, 250.0)]);
    for _ in 0..20 {
        frame(&mut g, &mut pad, &[t(1, Phase::Move, 120.0, 170.0)]);
    }
    assert!(g.player.feet.z < z - 2.0, "walked north: {} -> {}", z, g.player.feet.z);
    assert!(pad.stick().is_some());
    frame(&mut g, &mut pad, &[t(1, Phase::End, 120.0, 170.0)]);
    assert!(pad.stick().is_none());

    let yaw = g.player.yaw;
    frame(&mut g, &mut pad, &[t(2, Phase::Start, 500.0, 150.0)]);
    for k in 1..=5 {
        frame(&mut g, &mut pad, &[t(2, Phase::Move, 500.0 + k as f32 * 20.0, 150.0)]);
    }
    frame(&mut g, &mut pad, &[t(2, Phase::End, 600.0, 150.0)]);
    assert!(g.player.yaw < yaw - 0.2, "turned right: {yaw} -> {}", g.player.yaw);
    assert!(g.touch, "the HUD knows it is played by touch");
}

#[test]
fn a_tap_builds_at_the_crosshair_and_the_buttons_remove_and_undo() {
    let mut g = Game::new(Start::Sandbox(3));
    let mut pad = TouchPad::default();
    stand(&mut g, 30.5, 30.5);
    let slot = g.hotbar().iter().position(|s| *s == Some(EntityType::Machine(MachineType::Trash))).unwrap();
    while g.slot() != slot {
        press(&mut g, &mut pad, "Next");
    }
    frame(&mut g, &mut pad, &[]);
    let a = g.target.anchor.expect("aims at the ground");
    frame(&mut g, &mut pad, &[t(3, Phase::Start, 520.0, 120.0)]);
    frame(&mut g, &mut pad, &[t(3, Phase::End, 522.0, 121.0)]);
    frame(&mut g, &mut pad, &[]);
    assert!(g.sim.entity_at(a.0, a.1, Layer::Building).is_some(), "a tap built it");

    press(&mut g, &mut pad, "Hand");
    assert_eq!(g.hand, None);
    stand(&mut g, a.0 as f32 + 0.5, a.1 as f32 + 1.5);
    frame(&mut g, &mut pad, &[]);
    assert!(g.target.entity.is_some(), "aims at the trash");
    press(&mut g, &mut pad, "Dismantle");
    assert!(g.dismantling);
    frame(&mut g, &mut pad, &[t(3, Phase::Start, 520.0, 120.0)]);
    frame(&mut g, &mut pad, &[t(3, Phase::End, 520.0, 120.0)]);
    frame(&mut g, &mut pad, &[]);
    assert!(g.sim.entity_at(a.0, a.1, Layer::Building).is_none(), "removed");
    press(&mut g, &mut pad, "Undo");
    frame(&mut g, &mut pad, &[]);
    assert!(g.sim.entity_at(a.0, a.1, Layer::Building).is_some(), "undone");
}

#[test]
fn holding_build_and_looking_lays_a_belt_run() {
    let mut g = Game::new(Start::Sandbox(3));
    let mut pad = TouchPad::default();
    stand(&mut g, 30.5, 30.5);
    let slot = g.hotbar().iter().position(|s| *s == Some(EntityType::Belt)).unwrap();
    while g.slot() != slot {
        press(&mut g, &mut pad, "Next");
    }
    let build = TouchPad::layout(PHONE, View::Walk, false).into_iter().find(|b| b.button == Button::Build).unwrap();
    frame(&mut g, &mut pad, &[]);
    let first = g.target.anchor.unwrap();
    frame(&mut g, &mut pad, &[t(5, Phase::Start, build.centre.x, build.centre.y)]);
    for _ in 0..12 {
        // slide east while the thumb holds Build
        let f = g.player.feet;
        g.player.feet = Vec3::new(f.x + 0.2 * CELL, 0.0, f.z);
        frame(&mut g, &mut pad, &[]);
    }
    frame(&mut g, &mut pad, &[t(5, Phase::End, build.centre.x, build.centre.y)]);
    frame(&mut g, &mut pad, &[]);
    let last = g.target.anchor.unwrap();
    assert!(last.0 > first.0 + 1, "swept from {first:?} to {last:?}");
    for x in first.0..=last.0 {
        assert!(g.sim.entity_at(x, first.1, Layer::Building).is_some(), "gap at {x}");
    }
}

#[test]
fn research_opens_scrolls_by_drag_and_closes() {
    let mut g = Game::new(Start::Tutorial(1));
    let mut pad = TouchPad::default();
    press(&mut g, &mut pad, "Research");
    assert_eq!(g.panel, Some(Panel::Research));
    let yaw = g.player.yaw;
    frame(&mut g, &mut pad, &[t(4, Phase::Start, 400.0, 300.0)]);
    let f = pad.update(0.05, &[t(4, Phase::Move, 300.0, 200.0)], PHONE, g.view, true);
    assert_eq!(f.scroll, 100.0);
    assert_eq!(f.look, Vec2::ZERO);
    frame(&mut g, &mut pad, &[t(4, Phase::End, 300.0, 200.0)]);
    assert_eq!(g.player.yaw, yaw, "no looking around behind a window");
    press(&mut g, &mut pad, "Close");
    assert_eq!(g.panel, None);
}

#[test]
fn the_map_view_pans_with_the_stick() {
    let mut g = Game::new(Start::SeriesA);
    let mut pad = TouchPad::default();
    press(&mut g, &mut pad, "Map");
    assert_eq!(g.view, View::Overhead);
    let focus = g.overhead.focus;
    frame(&mut g, &mut pad, &[t(1, Phase::Start, 120.0, 250.0)]);
    for _ in 0..10 {
        frame(&mut g, &mut pad, &[t(1, Phase::Move, 200.0, 250.0)]);
    }
    assert!(g.overhead.focus.distance(focus) > 1.0, "panned");
    press(&mut g, &mut pad, "Walk");
    assert_eq!(g.view, View::Walk);
}

#[test]
fn a_tap_builds_in_a_new_tutorial_game_from_where_it_starts() {
    let mut g = Game::new(Start::Tutorial(1));
    let mut pad = TouchPad::default();
    let cash = g.sim.state().company.cash;
    frame(&mut g, &mut pad, &[t(3, Phase::Start, 420.0, 120.0)]);
    frame(&mut g, &mut pad, &[t(3, Phase::End, 420.0, 120.0)]);
    press(&mut g, &mut pad, "Next");
    frame(&mut g, &mut pad, &[]);
    // a belt: one tap for its start, one for its end
    for _ in 0..2 {
        frame(&mut g, &mut pad, &[t(3, Phase::Start, 520.0, 150.0)]);
        frame(&mut g, &mut pad, &[t(3, Phase::End, 520.0, 150.0)]);
    }
    for _ in 0..5 {
        frame(&mut g, &mut pad, &[]);
    }
    assert!(g.sim.state().company.cash < cash, "built and paid");
}

#[test]
fn a_tap_on_a_slow_phone_is_still_a_tap_but_a_long_press_is_not() {
    let mut pad = TouchPad::default();
    let f = |pad: &mut TouchPad, dt, ts: &[Touch]| pad.update(dt, ts, PHONE, View::Walk, false);
    f(&mut pad, 0.2, &[t(1, Phase::Start, 500.0, 150.0)]);
    f(&mut pad, 0.2, &[]);
    assert!(f(&mut pad, 0.2, &[t(1, Phase::End, 500.0, 150.0)]).tap, "three slow frames");
    f(&mut pad, 0.02, &[t(2, Phase::Start, 500.0, 150.0)]);
    for _ in 0..30 {
        f(&mut pad, 0.02, &[]);
    }
    assert!(!f(&mut pad, 0.02, &[t(2, Phase::End, 500.0, 150.0)]).tap, "held for 0.6 s");
}

#[test]
fn the_menu_button_opens_the_build_menu_and_a_tap_opens_a_machine() {
    let mut g = Game::new(Start::Sandbox(3));
    let mut pad = TouchPad::default();
    stand(&mut g, 30.5, 30.5);
    press(&mut g, &mut pad, "Menu");
    assert_eq!(g.panel, Some(Panel::Build));
    press(&mut g, &mut pad, "Close");
    assert_eq!(g.panel, None);

    let slot = g.hotbar().iter().position(|s| *s == Some(EntityType::Machine(MachineType::Trash))).unwrap();
    while g.slot() != slot {
        press(&mut g, &mut pad, "Next");
    }
    press(&mut g, &mut pad, "Build");
    press(&mut g, &mut pad, "Hand");
    frame(&mut g, &mut pad, &[]);
    assert!(g.target.entity.is_some(), "aims at the trash");
    frame(&mut g, &mut pad, &[t(3, Phase::Start, 520.0, 120.0)]);
    frame(&mut g, &mut pad, &[t(3, Phase::End, 520.0, 120.0)]);
    assert_eq!(g.panel, Some(Panel::Machine(g.target.entity.unwrap())));
}
