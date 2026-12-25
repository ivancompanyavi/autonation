//! Saved games, headless: the slots, the autosave, the format, and saves from every phase of the game so far.
//!
//! `tests/saves/` holds one save per format it still reads, as the game wrote it, and two from before the
//! rules changed (2026-12-24), which it must refuse with a reason. They are never edited: when `FORMAT` goes
//! up, add one.

use autonation_client::menu::Act;
use autonation_client::saves::{self, AUTOSAVE_SECONDS, FORMAT, Found, Memory, OLDEST, OLD_SAVE, Place};
use autonation_client::{Command, Game, Input, Start, Storage};
use autonation_sim::config::Level;
use autonation_sim::scenarios::{GarageLineOptions, garage_line_actions, research_line_actions, second_office_actions};
use autonation_sim::{ActionKind, EntityType, MachineType};

fn file(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/saves").join(format!("{name}.json"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn press(g: &mut Game, disk: &mut Memory, commands: Vec<Command>) {
    g.frame(&Input { dt: 0.05, commands, ..Input::default() }, disk);
}

fn menu(g: &mut Game, disk: &mut Memory, acts: Vec<Act>) {
    press(g, disk, acts.into_iter().map(Command::Menu).collect());
}

#[test]
fn every_save_format_has_a_file_that_loads_and_plays_on() {
    for format in OLDEST..=FORMAT {
        let mut l = saves::read(&file(&format!("format-{format}"))).unwrap_or_else(|e| panic!("format {format}: {e}"));
        assert_eq!((l.head.name.as_str(), l.head.round.as_str()), ("Hallucorp", "Garage"));
        assert!(l.head.player().is_some() && l.head.hotbar().iter().flatten().count() > 0);
        let st = l.sim.state();
        assert!(st.campaign && st.campus && st.entities.len() > 25);
        let (tick, sold) = (st.tick, st.stats.shipped);
        assert!(sold > 0);
        l.sim.run(4000);
        assert_eq!(l.sim.state().tick, tick + 4000);
        assert!(l.sim.state().stats.shipped > sold, "format {format} stands still");
    }
}

#[test]
fn a_company_from_the_old_rules_says_why_it_cannot_go_on() {
    for name in ["before-the-phases-garage", "format-2", "format-4"] {
        let mut disk = Memory::default();
        disk.files.insert(OLD_SAVE.into(), file(name));
        let mut g = Game::title();
        menu(&mut g, &mut disk, vec![Act::Load(Place::Slot(1))]);
        assert!(g.at_title() && g.notice.as_ref().unwrap().0.contains("older version"), "{name}: {:?}", g.notice);
        assert_eq!(disk.files[OLD_SAVE], file(name), "the file is left alone");
    }
}

#[test]
fn a_slot_brings_back_the_factory_the_player_and_the_hotbar() {
    let mut disk = Memory { now: 1_000_000, ..Memory::default() };
    let mut g = Game::new(Start::SeriesA);
    press(&mut g, &mut disk, vec![Command::ToggleBuildMenu, Command::Hover(EntityType::Machine(MachineType::Trash)), Command::Slot(3)]);
    press(&mut g, &mut disk, vec![Command::ToggleBuildMenu]);
    g.player.yaw = 1.25;
    g.player.feet.x += 1.0;
    g.player.feet.y = g.player.ground();
    press(&mut g, &mut disk, vec![Command::Save]);
    let menus = g.menu.clone().expect("asks for a slot the first time");
    assert_eq!(menus.page(), &autonation_client::menu::Page::Save);
    menu(&mut g, &mut disk, vec![Act::SaveTo(2)]);
    assert!(g.menu.is_none());
    let (player, bar, state) = (g.player, g.hotbar(), g.sim.serialize());

    let mut g = Game::title();
    menu(&mut g, &mut disk, vec![Act::Load(Place::Slot(2))]);
    assert_eq!((g.player.feet, g.player.yaw, g.hotbar()), (player.feet, player.yaw, bar));
    // it played one frame since
    assert_eq!(g.sim.state().tick, serde_json::from_str::<serde_json::Value>(&state).unwrap()["tick"].as_u64().unwrap());
    // the save key now writes to the same slot without asking
    g.sim.run(100);
    press(&mut g, &mut disk, vec![Command::Save]);
    assert!(g.menu.is_none());
    let Found::Game(head) = saves::look(&disk, Place::Slot(2)) else { panic!() };
    assert_eq!((head.tick, head.saved_at), (g.company.saved, 1_000_000));
    assert_eq!(saves::look(&disk, Place::Slot(1)), Found::Nothing);
}

#[test]
fn what_cannot_be_loaded_says_why_and_changes_nothing() {
    let newer = format!("{{\"format\":{},\"head\":{{}},\"world\":[]}}", FORMAT + 1);
    let unknown = file(&format!("format-{FORMAT}")).replace("\"rng\"", "\"dice\"");
    for (text, why) in [("{\"tick\": 12", "damaged"), ("not json", "damaged"), (newer.as_str(), "newer version"), (unknown.as_str(), "can't read its factory"), ("[]", "damaged")] {
        let mut disk = Memory::default();
        disk.files.insert(Place::Slot(3).file(), text.into());
        match saves::look(&disk, Place::Slot(3)) {
            Found::Broken(said) => assert!(said.contains(why), "{said}"),
            // the list doesn't look inside a factory
            _ => assert_eq!(text, unknown),
        }
        let mut g = Game::new(Start::Tutorial(1));
        let before = g.sim.serialize();
        press(&mut g, &mut disk, vec![Command::Load, Command::Menu(Act::Load(Place::Slot(3)))]);
        assert_eq!(g.sim.serialize(), before);
        assert!(g.notice.as_ref().unwrap().0.contains(why), "{:?}", g.notice);
        assert!(g.menu.is_some(), "still choosing");
    }
}

#[test]
fn a_company_saves_itself_every_five_minutes_and_a_sandbox_does_not() {
    for (start, saves_itself) in [(Start::Tutorial(1), true), (Start::Sandbox(1), false)] {
        let mut disk = Memory::default();
        let mut g = Game::new(start);
        let frames = |g: &mut Game, disk: &mut Memory, seconds: f32| {
            for _ in 0..(seconds / 0.25) as u32 {
                g.frame(&Input { dt: 0.25, ..Input::default() }, disk);
            }
        };
        frames(&mut g, &mut disk, AUTOSAVE_SECONDS - 10.0);
        // time in a menu or on pause is not play
        press(&mut g, &mut disk, vec![Command::OpenMenu]);
        frames(&mut g, &mut disk, 60.0);
        press(&mut g, &mut disk, vec![Command::Close, Command::Pause]);
        frames(&mut g, &mut disk, 60.0);
        press(&mut g, &mut disk, vec![Command::Pause]);
        assert_eq!(disk.files.len(), 0);
        frames(&mut g, &mut disk, 12.0);
        assert_eq!(disk.read(&Place::Auto.file()).is_some(), saves_itself);
        // the player's own slots are the player's
        assert!(Place::slots().all(|p| saves::look(&disk, p) == Found::Nothing));
    }
}

#[test]
fn closing_the_window_keeps_what_a_company_did() {
    let mut disk = Memory::default();
    let mut g = Game::new(Start::Tutorial(1));
    g.sim.run(500);
    g.closing(&mut disk);
    let auto = saves::load(&disk, Place::Auto).unwrap().unwrap();
    assert_eq!(auto.sim.serialize(), g.sim.serialize());
    // neither the title screen nor a sandbox writes over it
    Game::title().closing(&mut disk);
    let mut sandbox = Game::new(Start::SeriesA);
    sandbox.sim.run(500);
    sandbox.closing(&mut disk);
    assert_eq!(saves::load(&disk, Place::Auto).unwrap().unwrap().sim.serialize(), g.sim.serialize());
}

#[test]
fn a_full_disk_is_no_way_to_lose_a_company() {
    let mut disk = Memory { full: true, ..Memory::default() };
    let mut g = Game::new(Start::Tutorial(1));
    g.sim.run(2000);
    menu(&mut g, &mut disk, vec![]);
    press(&mut g, &mut disk, vec![Command::OpenMenu, Command::Menu(Act::Open(autonation_client::menu::Page::Save)), Command::Menu(Act::SaveTo(1))]);
    assert!(g.menu.is_some() && g.notice.as_ref().unwrap().0.contains("Could not save"));
    // leaving asks, because it could not save itself
    use autonation_client::menu::{Away, Page};
    menu(&mut g, &mut disk, vec![Act::Open(Page::Leaving(Away::Quit))]);
    assert!(!g.quit);
    assert_eq!(g.menu.as_ref().unwrap().page(), &Page::Leaving(Away::Quit));
    menu(&mut g, &mut disk, vec![Act::Leave(Away::Quit)]);
    assert!(g.quit);
}

/// Writes `tests/saves/format-<FORMAT>.json`: run it once when `FORMAT` goes up, with `-- --ignored`.
#[test]
#[ignore = "writes a file"]
fn write_a_save_in_the_newest_format() {
    let mut disk = Memory { now: 1_798_000_000, ..Memory::default() };
    let mut g = Game::new(Start::Tutorial(1));
    g.sim.state_mut().company.cash = 1e6;
    g.sim.queue(ActionKind::SkipTutorial);
    for a in garage_line_actions(&GarageLineOptions::default()) {
        g.sim.queue(a);
    }
    g.sim.run(6000);
    // with what the first sprints open
    for a in second_office_actions(Level::Junior).into_iter().chain(research_line_actions(Level::Junior)) {
        g.sim.queue(a);
    }
    g.sim.run(3000);
    g.company.name = "Hallucorp".into();
    press(&mut g, &mut disk, vec![Command::OpenMenu, Command::Menu(Act::Open(autonation_client::menu::Page::Save)), Command::Menu(Act::SaveTo(1))]);
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/saves/format-{FORMAT}.json"));
    std::fs::write(path, &disk.files[&Place::Slot(1).file()]).unwrap();
}
