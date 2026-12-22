//! What tells the player about the campus: the map by storeys, the hints, the links' panel, the shutters.

use autonation_client::campus_guide::storey_name;
use autonation_client::hud::{Tone, hud};
use autonation_client::place::corner;
use autonation_client::player::Player;
use autonation_client::room::{self, When};
use autonation_client::sound::Cue;
use autonation_client::{Command, Game, Input, Panel, Start, Storage, View};
use autonation_sim::config::{AREAS, LEVEL_ROWS};
use autonation_sim::{EntityType, Layer, MachineType};
use glam::Vec3;

struct NoDisk;
impl Storage for NoDisk {
    fn read(&self) -> Option<String> {
        None
    }
    fn write(&mut self, _: &str) -> bool {
        true
    }
}

fn frame(g: &mut Game, commands: Vec<Command>) {
    g.frame(&Input { dt: 0.05, pointer_locked: true, commands, ..Input::default() }, &mut NoDisk);
}

/// A campaign that has just closed its first round, with cash for the hall.
fn at_seed() -> Game {
    let mut g = Game::new(Start::Tutorial(1));
    frame(&mut g, vec![Command::SkipTutorial]);
    let st = g.sim.state_mut();
    st.milestones_reached.push(1);
    st.company.cash = 1e6;
    g.said = None;
    g
}

fn stand_in(g: &mut Game, area: &str) {
    let a = AREAS.iter().find(|a| a.id == area).unwrap();
    g.player = Player::at(corner(a.x + 2, a.row() + 5), 0.0, 0.0);
}

#[test]
fn an_area_is_offered_until_research_is_opened_and_shown_the_way_to_once_bought() {
    let mut g = at_seed();
    let note = hud(&mut g, false).note.expect("something to say");
    assert_eq!(note.title, "Room to grow");
    assert!(note.text.contains("Tab") && note.text.contains('$'), "{}", note.text);
    frame(&mut g, vec![Command::ToggleResearch]);
    frame(&mut g, vec![Command::ToggleResearch]);
    assert!(hud(&mut g, false).note.is_none_or(|n| n.title != "Room to grow"), "it was looked at");

    frame(&mut g, vec![Command::Buy("office-hall".into())]);
    frame(&mut g, vec![]);
    g.said = None;
    assert_eq!(hud(&mut g, false).note.map(|n| n.title), Some("New: Office hall".to_string()));
    stand_in(&mut g, "office-hall");
    frame(&mut g, vec![]);
    frame(&mut g, vec![]);
    assert!(hud(&mut g, false).note.is_none_or(|n| !n.title.starts_with("New")), "they have been there");
}

#[test]
fn a_sandbox_is_not_sold_anything() {
    let mut g = Game::new(Start::Sandbox(1));
    assert_eq!(hud(&mut g, false).note, None);
}

#[test]
fn shutters_go_up_when_the_area_is_bought() {
    let mut g = at_seed();
    frame(&mut g, vec![]);
    let shut = When::ForSale("office-hall");
    assert_eq!(g.part(shut, true), Some(0.0));
    let mut heard = false;
    g.frame(&Input { dt: 0.05, commands: vec![Command::Buy("office-hall".into())], ..Input::default() }, &mut NoDisk);
    heard |= g.sound.cues.iter().any(|c| c.cue == Cue::Shutter && c.at.is_some());
    let mut last = 0.0;
    for _ in 0..40 {
        frame(&mut g, vec![]);
        heard |= g.sound.cues.iter().any(|c| c.cue == Cue::Shutter);
        let now = g.part(shut, true).expect("still on its way up");
        assert!(now >= last);
        last = now;
    }
    assert!(heard && last > 1.0);
    assert_eq!(g.part(shut, false), None, "anything else is just gone");
    for _ in 0..60 {
        frame(&mut g, vec![]);
    }
    assert_eq!(g.part(shut, true), None);
}

#[test]
fn the_map_shows_one_storey_at_a_time_and_names_its_areas() {
    let mut g = at_seed();
    assert!(hud(&mut g, false).areas.is_empty() && g.storey().is_none());
    frame(&mut g, vec![Command::ToggleView]);
    let ground = hud(&mut g, false);
    assert_eq!((g.view, g.storey()), (View::Overhead, Some(0)));
    assert_eq!(ground.keys[0].title, storey_name(0));
    let label = |h: &autonation_client::hud::Hud, name: &str| h.areas.iter().find(|a| a.name == name).cloned();
    assert_eq!(label(&ground, "Garage").unwrap().tone, Tone::Good);
    let hall = label(&ground, "Office hall").unwrap();
    assert!(hall.detail.starts_with("For sale: $"), "{}", hall.detail);
    assert!(label(&ground, "Data center").unwrap().detail.contains("from Series C"));
    assert!(label(&ground, "Annex").is_none());

    frame(&mut g, vec![Command::OtherStorey]);
    let upper = hud(&mut g, false);
    assert_eq!(g.storey(), Some(1));
    assert!(label(&upper, "Annex").is_some() && label(&upper, "Garage").is_none());
    // nobody is put down in a building that is not theirs
    let before = g.player.feet;
    frame(&mut g, vec![Command::ToggleView]);
    assert_eq!(g.player.feet, before);
}

#[test]
fn a_link_says_what_it_joins_and_carries() {
    let mut g = Game::new(Start::Products);
    let lift = g.sim.state().entities.values().filter_map(|e| e.as_machine()).find(|m| m.ty == MachineType::BeltLift).unwrap().id;
    g.panel = Some(Panel::Machine(lift));
    let p = hud(&mut g, false).machine.unwrap();
    let fact = |what: &str| p.facts.iter().find(|f| f.0 == what).unwrap_or_else(|| panic!("{what}: {:?}", p.facts)).1.clone();
    assert!(fact("Carries at most").ends_with("items/s"));
    assert_eq!(fact("Other end"), "Office hall, connected");
    let up = p.buttons.iter().find(|b| b.label.starts_with("Upgrade to")).expect("a better lift");
    assert!(up.enabled);

    g.panel = Some(Panel::Build);
    g.hovered = Some(EntityType::Machine(MachineType::BeltLift));
    let card = hud(&mut g, false).build_menu.unwrap().card;
    assert!(card.facts.contains(&("Joins".to_string(), "Office hall and second floor".to_string())), "{:?}", card.facts);
}

#[test]
fn a_lift_is_built_from_either_floor() {
    let mut g = Game::new(Start::Sandbox(1));
    for (row, other) in [(10, LEVEL_ROWS + 10), (LEVEL_ROWS + 14, 14)] {
        g.player = Player::at(corner(40, row + 3) + Vec3::X * 2.0, 0.0, -0.3);
        frame(&mut g, vec![Command::Hold(EntityType::Machine(MachineType::BeltLift))]);
        let (x, y) = g.target.anchor.expect("aims at the floor");
        assert_eq!(g.target.blocked, None);
        g.frame(&Input { dt: 0.05, pointer_locked: true, primary_pressed: true, primary_held: true, ..Input::default() }, &mut NoDisk);
        frame(&mut g, vec![]);
        assert!(g.sim.entity_at(x, y, Layer::Building).is_some());
        assert!(g.sim.entity_at(x, y + other - row, Layer::Building).is_some(), "its other end");
    }
}

/// What is said to be indoors casts no shadow seen from afar: a wall or a roof among it would let the sun in.
#[test]
fn what_is_indoors_stands_in_a_room() {
    let pieces = &room::campus().pieces;
    let inside: Vec<_> = pieces.iter().filter(|p| p.indoors).collect();
    assert!(inside.len() > 100);
    for p in inside {
        // signs hang on the wall itself
        let from_wall = p.model.pos + glam::Quat::from_rotation_y(p.model.yaw) * Vec3::new(0.0, 1.0, -0.5);
        assert!(room::indoors(from_wall), "{p:?} is not in a room");
        for shell in ["_wall", "_plain", "_gate", "roof", "deck", "_post", "_corner"] {
            assert!(!p.model.file.contains(shell), "{p:?} is part of the building");
        }
    }
}
