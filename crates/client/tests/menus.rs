//! The title screen and the pause menu, headless.

use autonation_client::capture::Params;
use autonation_client::hud::{Button, Weight, hud};
use autonation_client::menu::{Act, Away, Block, Page, TITLE};
use autonation_client::saves::{self, Memory, NAME_LENGTH, Place, Storage};
use autonation_client::{Command, Game, Input, Panel, Start, View};
use autonation_sim::{EntityType, MachineType};

fn press(g: &mut Game, disk: &mut Memory, commands: Vec<Command>) {
    g.frame(&Input { dt: 0.05, pointer_locked: true, commands, ..Input::default() }, disk);
}

fn buttons(g: &mut Game) -> Vec<Button> {
    let s = hud(g, false).menu.expect("a menu is open");
    let listed = s.blocks.into_iter().filter_map(|b| if let Block::Buttons(b) = b { Some(b.buttons) } else { None }).flatten();
    listed.chain(s.back).collect()
}

fn labels(g: &mut Game) -> Vec<String> {
    buttons(g).into_iter().map(|b| b.label).collect()
}

/// Click the button that says so.
fn click(g: &mut Game, disk: &mut Memory, label: &str) {
    let all = buttons(g);
    let b = all.iter().find(|b| b.label == label).unwrap_or_else(|| panic!("no {label} in {:?}", all.iter().map(|b| &b.label).collect::<Vec<_>>()));
    assert!(b.enabled, "{label} is off");
    press(g, disk, vec![b.command.clone()]);
}

fn title(g: &mut Game) -> String {
    hud(g, false).menu.map(|m| m.title).unwrap_or_default()
}

#[test]
fn the_game_opens_on_the_title_unless_told_what_to_play() {
    let with = |key: &'static str| Params::read(move |k| (k == key).then(|| "1".to_string())).title;
    assert!(Params::read(|_| None).title);
    assert!(!with("scenario") && !with("capture") && !with("ticks"));
    let mut g = autonation_client::capture::start(&Params::read(|_| None));
    assert!(g.at_title());
    assert_eq!(title(&mut g), TITLE);
}

#[test]
fn nothing_runs_behind_a_menu() {
    let mut disk = Memory::default();
    let mut g = Game::title();
    let mut paused = Game::new(Start::SeriesA);
    press(&mut paused, &mut disk, vec![Command::OpenMenu]);
    for g in [&mut g, &mut paused] {
        let (state, feet) = (g.sim.serialize(), g.player.feet);
        for _ in 0..100 {
            let input = Input { dt: 0.05, wish: glam::Vec2::ONE, jump: true, pointer_locked: true, primary_pressed: true, ..Input::default() };
            g.frame(&input, &mut disk);
        }
        // keys of the game do nothing either
        press(g, &mut disk, vec![Command::ToggleBuildMenu, Command::Pitch, Command::Undo, Command::Faster, Command::ToggleView, Command::Hold(EntityType::Belt)]);
        assert_eq!(g.sim.serialize(), state);
        assert_eq!((g.player.feet, g.speed, g.view, g.panel, g.hand), (feet, 1, View::Walk, None, None));
        let h = hud(g, false);
        assert!(h.hotbar.is_empty() && h.keys.is_empty() && !h.crosshair && h.note.is_none());
        assert!(autonation_client::sound::mix(g).loops.is_empty(), "the machines are silent");
    }
}

#[test]
fn esc_closes_the_window_then_puts_the_tool_away_then_pauses_and_resumes() {
    let mut disk = Memory::default();
    let mut g = Game::new(Start::Sandbox(1));
    let esc = |g: &mut Game, disk: &mut Memory| press(g, disk, vec![Command::Close]);
    press(&mut g, &mut disk, vec![Command::Hold(EntityType::Machine(MachineType::Trash)), Command::ToggleResearch]);
    esc(&mut g, &mut disk);
    assert!(g.panel.is_none() && g.hand.is_some());
    esc(&mut g, &mut disk);
    assert!(g.hand.is_none() && g.menu.is_none());
    esc(&mut g, &mut disk);
    assert_eq!(title(&mut g), "Paused");
    click(&mut g, &mut disk, "Load game");
    esc(&mut g, &mut disk);
    assert_eq!(title(&mut g), "Paused", "one page back");
    let tick = g.sim.state().tick;
    esc(&mut g, &mut disk);
    assert!(g.menu.is_none());
    press(&mut g, &mut disk, vec![]);
    assert!(g.sim.state().tick > tick, "it goes on");
    // Esc never leaves the title screen
    let mut g = Game::title();
    esc(&mut g, &mut disk);
    assert!(g.at_title());
}

#[test]
fn continue_goes_on_with_the_latest_save() {
    let mut disk = Memory { now: 1000, ..Memory::default() };
    let mut g = Game::title();
    press(&mut g, &mut disk, vec![]);
    let b = buttons(&mut g);
    assert_eq!((b[0].label.as_str(), b[0].weight), ("New game", Weight::Primary), "nothing to continue");
    assert!(!b[1].enabled, "nor to load");
    click(&mut g, &mut disk, "New game");
    click(&mut g, &mut disk, "New company");
    assert!(g.sim.state().campaign && !g.sim.state().tutorial.done && !g.company.name.is_empty());
    let name = g.company.name.clone();
    // past the opening
    press(&mut g, &mut disk, vec![Command::Close]);
    for _ in 0..200 {
        press(&mut g, &mut disk, vec![]);
    }
    disk.now = 2000;
    press(&mut g, &mut disk, vec![Command::OpenMenu]);
    let state = g.sim.serialize();
    click(&mut g, &mut disk, "Main menu");
    assert!(g.at_title());
    let first = buttons(&mut g).remove(0);
    assert!(first.label == "Continue" && first.detail.contains(&name) && first.detail.contains("Garage"), "{first:?}");
    click(&mut g, &mut disk, "Continue");
    assert!(g.menu.is_none());
    assert_eq!((g.sim.serialize(), g.company.name.clone()), (state, name));
}

#[test]
fn a_save_gets_the_name_the_player_types() {
    let mut disk = Memory { now: 1000, ..Memory::default() };
    let mut g = Game::new(Start::Tutorial(1));
    press(&mut g, &mut disk, vec![Command::OpenMenu]);
    click(&mut g, &mut disk, "Save game");
    click(&mut g, &mut disk, "Empty");
    let m = g.menu.clone().unwrap();
    assert!(m.typing() && m.name == g.company.name, "its own name to begin with");
    let erase = vec![Command::Menu(Act::Erase); 40];
    press(&mut g, &mut disk, erase);
    assert!(!buttons(&mut g)[0].enabled, "it needs a name");
    press(&mut g, &mut disk, vec![Command::Menu(Act::Accept)]);
    assert!(g.menu.is_some());
    let typed: Vec<Command> = "Ñandú \"game\": & Co, and far too many words".chars().map(|c| Command::Menu(Act::Type(c))).collect();
    press(&mut g, &mut disk, typed);
    press(&mut g, &mut disk, vec![Command::Menu(Act::Accept)]);
    assert!(g.menu.is_none());
    let l = saves::load(&disk, Place::Slot(1)).unwrap().unwrap();
    assert!((NAME_LENGTH - 1..=NAME_LENGTH).contains(&l.head.name.chars().count()), "cut short: {}", l.head.name);
    assert!(l.head.name.starts_with("Ñandú \"game\": & Co"));
    // the list shows it, and when it was
    disk.now += 300;
    press(&mut g, &mut disk, vec![Command::Load]);
    let card = buttons(&mut g).into_iter().find(|b| b.badge == "Slot 1").unwrap();
    assert!(card.label == l.head.name && card.detail.contains("5 minutes ago"), "{card:?}");
}

#[test]
fn saving_over_another_company_says_so() {
    let mut disk = Memory { now: 1000, ..Memory::default() };
    let mut g = Game::new(Start::Tutorial(1));
    press(&mut g, &mut disk, vec![Command::Save, Command::Menu(Act::SaveTo(1))]);
    // the same company: no warning
    press(&mut g, &mut disk, vec![Command::OpenMenu, Command::Menu(Act::Open(Page::Save))]);
    press(&mut g, &mut disk, vec![Command::Menu(Act::Open(Page::Name(1)))]);
    assert_eq!(buttons(&mut g)[0].label, "Save");
    disk.now = 5000;
    let mut other = Game::new(Start::Tutorial(2));
    press(&mut other, &mut disk, vec![Command::Save]);
    press(&mut other, &mut disk, vec![Command::Menu(Act::Open(Page::Name(1)))]);
    let b = buttons(&mut other).remove(0);
    assert_eq!((b.label.as_str(), b.weight), ("Replace and save", Weight::Danger));
}

#[test]
fn leaving_a_sandbox_asks_first() {
    let mut disk = Memory::default();
    let mut g = Game::new(Start::SeriesA);
    press(&mut g, &mut disk, vec![Command::OpenMenu]);
    click(&mut g, &mut disk, "Main menu");
    assert!(g.at_title(), "nothing done yet, nothing to lose");
    let mut g = Game::new(Start::SeriesA);
    g.desktop = true;
    g.sim.run(20 * 60 * 5);
    press(&mut g, &mut disk, vec![Command::OpenMenu]);
    click(&mut g, &mut disk, "Quit to desktop");
    assert!(!g.quit && title(&mut g) == "Leave without saving?");
    click(&mut g, &mut disk, "Back");
    press(&mut g, &mut disk, vec![Command::Menu(Act::Open(Page::Leaving(Away::Title)))]);
    click(&mut g, &mut disk, "Leave without saving");
    assert!(g.at_title() && disk.files.is_empty());
    assert!(g.desktop && labels(&mut g).contains(&"Quit to desktop".into()));
    g.desktop = false;
    assert!(!labels(&mut g).contains(&"Quit to desktop".into()), "a page in a browser can't quit");
}

#[test]
fn a_new_company_does_not_silently_replace_the_last_one() {
    let mut disk = Memory { now: 1000, ..Memory::default() };
    let mut old = Game::new(Start::Tutorial(1));
    old.sim.run(4000);
    old.closing(&mut disk);
    let mut g = Game::title();
    press(&mut g, &mut disk, vec![]);
    click(&mut g, &mut disk, "New game");
    click(&mut g, &mut disk, "New company");
    assert_eq!(title(&mut g), "Start another company?");
    click(&mut g, &mut disk, "Keep it in slot 1 and start");
    assert!(g.menu.is_none() && g.sim.state().tick < 10);
    let kept = saves::load(&disk, Place::Slot(1)).unwrap().unwrap();
    assert_eq!(kept.sim.serialize(), old.sim.serialize());
    // now that a slot has it, the next one starts at once
    let mut g = Game::title();
    press(&mut g, &mut disk, vec![]);
    click(&mut g, &mut disk, "New game");
    click(&mut g, &mut disk, "New company");
    assert!(g.menu.is_none());
}

#[test]
fn a_menu_covers_an_open_window() {
    let mut disk = Memory::default();
    let mut g = Game::new(Start::SeriesA);
    press(&mut g, &mut disk, vec![Command::ToggleResearch]);
    assert_eq!(g.panel, Some(Panel::Research));
    press(&mut g, &mut disk, vec![Command::OpenMenu]);
    assert!(g.panel.is_none() && g.covered());
}

#[test]
fn a_shop_job_can_be_tried_without_losing_the_own_company() {
    let mut disk = Memory { now: 1000, ..Memory::default() };
    // a company of one's own, in the autosave only
    let mut g = Game::new(Start::Tutorial(1));
    for _ in 0..200 {
        press(&mut g, &mut disk, vec![]);
    }
    press(&mut g, &mut disk, vec![Command::OpenMenu]);
    click(&mut g, &mut disk, "Main menu");
    let mine = disk.read(&Place::Auto.file()).expect("an autosave");

    click(&mut g, &mut disk, "New game");
    click(&mut g, &mut disk, "Hire & Sons");
    assert!(g.menu.is_none() && g.sim.state().campaign && g.sim.state().jobs.is_empty());
    press(&mut g, &mut disk, vec![]);
    press(&mut g, &mut disk, vec![Command::Interact]);
    assert_eq!(hud(&mut g, false).conversation.expect("he is right there").name, "Mr Hire");
    g.sim.run(20 * 600);
    g.closing(&mut disk);
    assert_eq!(disk.read(&Place::Auto.file()).as_ref(), Some(&mine), "it is left alone");
    // once it is kept it is a company like any other
    g.company.slot = Some(1);
    g.closing(&mut disk);
    assert_ne!(disk.read(&Place::Auto.file()), Some(mine));
}
