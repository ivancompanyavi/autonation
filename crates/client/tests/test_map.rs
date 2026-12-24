//! The test map as the player finds it. What stands on it is the sim's business (its own `tests/test_map.rs`).

use autonation_client::gear::Gear;
use autonation_client::hud::hud;
use autonation_client::saves::{Memory, Place, Storage};
use autonation_client::{Command, Game, Input, Start};
use autonation_sim::config::building;
use autonation_sim::entities::PLACEABLE;
use glam::Vec2;

fn frame(g: &mut Game, disk: &mut Memory, input: Input) {
    g.frame(&Input { dt: 0.05, pointer_locked: true, ..input }, disk);
}

#[test]
fn one_starts_on_free_floor_with_everything_to_build() {
    let (mut g, mut disk) = (Game::new(Start::TestMap), Memory::default());
    let from = g.player.feet;
    for _ in 0..40 {
        frame(&mut g, &mut disk, Input { wish: Vec2::X, ..Input::default() });
    }
    assert!(g.player.feet.distance(from) > 2.0, "stuck at {from}");
    let open = g.sim.buildable_types();
    let shut: Vec<_> = PLACEABLE.iter().filter(|t| !open.contains(t)).collect();
    assert!(shut.is_empty(), "{shut:?}");
}

#[test]
fn the_laptop_finds_every_recipe() {
    let (mut g, mut disk) = (Game::new(Start::TestMap), Memory::default());
    frame(&mut g, &mut disk, Input { commands: vec![Command::Use(Gear::Laptop)], ..Input::default() });
    let names: Vec<String> = hud(&mut g, false).list.expect("open").1.into_iter().flat_map(|s| s.buttons).map(|b| b.label).collect();
    for def in PLACEABLE.iter().filter_map(|t| t.machine()).map(building) {
        for r in def.recipes {
            assert!(names.contains(&format!("{}: {}", def.name, r.name)), "{}: {}", def.name, r.name);
        }
    }
}

/// It is a company, but not the player's.
#[test]
fn it_does_not_write_over_the_autosave() {
    let (mut g, mut disk) = (Game::new(Start::TestMap), Memory::default());
    for _ in 0..200 {
        frame(&mut g, &mut disk, Input { dt: 2.0, ..Input::default() });
    }
    assert!(disk.read(&Place::Auto.file()).is_none());
}
