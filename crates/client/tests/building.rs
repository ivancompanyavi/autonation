//! The build menu, the hologram, dismantle mode and the machine panel, headless.

use autonation_client::menu::Act;
use autonation_client::saves::{Memory, Place};
use autonation_client::build_menu::{Category, menu_order};
use autonation_client::hud::{Hud, Tone, Weight, hud};
use autonation_client::models::CELL;
use autonation_client::scene::{highlight, hologram};
use autonation_client::{Command, Game, Input, Panel, Start, View};
use autonation_sim::config::{LEVEL_ROWS, LinkRoute, building};
use autonation_sim::inspect::ladder_view;
use autonation_sim::tutorial::all_types;
use autonation_sim::{ActionKind, EntityType, Layer, LineType, MachineType};
use glam::{Vec2, Vec3};

const DOCK: EntityType = EntityType::Machine(MachineType::ShipIt);
const TRASH: EntityType = EntityType::Machine(MachineType::Trash);
const RECEPTION: EntityType = EntityType::Machine(MachineType::Reception);
const GENERATOR: EntityType = EntityType::Machine(MachineType::Generator);
const POWER: EntityType = EntityType::Line(LineType::PowerLine);

fn frame(g: &mut Game, input: Input) {
    g.frame(&Input { dt: 0.05, pointer_locked: true, ..input }, &mut Memory::default());
}

fn run(g: &mut Game, c: Command) {
    frame(g, Input { commands: vec![c], ..Input::default() });
}

fn click(g: &mut Game) {
    frame(g, Input { primary_pressed: true, primary_held: true, ..Input::default() });
    frame(g, Input::default());
}

/// Stand at cell (x, y), looking north and down at the cell about one ahead.
fn stand(g: &mut Game, x: f32, y: f32) {
    g.player.feet = Vec3::new(x * CELL, 0.0, y * CELL);
    g.player.yaw = 0.0;
    g.player.pitch = -0.35;
    frame(g, Input::default());
}

fn put(g: &mut Game, ty: EntityType, x: i32, y: i32) -> u32 {
    let next = g.sim.state().next_id;
    g.sim.queue(ActionKind::Place { ty, x, y, dir: Some(1), model: None, tier: None });
    g.sim.apply_pending();
    assert!(g.sim.entity(next).is_some(), "placed {ty:?}");
    next
}

fn look(g: &mut Game) -> Hud {
    hud(g, false)
}

// ---- build menu ----

#[test]
fn the_menu_lists_every_type_once_under_its_category() {
    let mut g = Game::new(Start::Sandbox(1));
    run(&mut g, Command::ToggleBuildMenu);
    assert_eq!(g.panel, Some(Panel::Build));
    let menu = look(&mut g).build_menu.expect("open");
    assert_eq!(menu.columns.len(), Category::ALL.len());
    let listed: Vec<EntityType> = menu.columns.iter().flat_map(|c| c.entries.iter().map(|e| e.ty)).collect();
    assert_eq!(listed, menu_order());
    assert_eq!(listed.len(), all_types().len());
    assert!(menu.columns.iter().all(|c| !c.entries.is_empty()));
    assert!(menu.columns.iter().flat_map(|c| &c.entries).all(|e| e.unlocked && e.affordable && e.note.is_empty()));
    run(&mut g, Command::ToggleBuildMenu);
    assert_eq!(g.panel, None);
}

#[test]
fn a_new_game_shows_prices_and_how_locked_buildings_open() {
    let mut g = Game::new(Start::Tutorial(1));
    run(&mut g, Command::ToggleBuildMenu);
    let entries: Vec<_> = look(&mut g).build_menu.unwrap().columns.into_iter().flat_map(|c| c.entries).collect();
    let find = |ty| entries.iter().find(|e| e.ty == ty).unwrap();
    assert!(find(RECEPTION).unlocked && find(RECEPTION).note.starts_with('$'));
    assert!(!find(GENERATOR).unlocked);
    assert_eq!(find(GENERATOR).note, "Opens at Seed");
    // the sprints of the next round open this one
    assert!(!find(MachineType::AiLab.into()).unlocked);
    // two rounds away is a surprise
    for later in [MachineType::Coder, MachineType::Manager, MachineType::Boardroom] {
        assert!(entries.iter().all(|e| e.ty != later.into()), "{later:?}");
    }
    // a locked building can't be taken in hand, and says why
    run(&mut g, Command::Hold(GENERATOR));
    assert_eq!(g.hand, None);
    assert_eq!(g.panel, Some(Panel::Build), "the menu stays open");
    assert!(g.notice.as_ref().unwrap().0.contains("Seed"));
    // an open one can, and the menu closes
    run(&mut g, Command::Hold(RECEPTION));
    assert_eq!((g.hand, g.panel), (Some(RECEPTION), None));
}

#[test]
fn every_building_comes_into_the_menu_locked_and_none_leaves_it() {
    let mut g = Game::new(Start::Tutorial(1));
    run(&mut g, Command::SkipTutorial);
    run(&mut g, Command::ToggleBuildMenu);
    let mut before: Vec<EntityType> = vec![];
    for closed in 0..=5 {
        g.sim.state_mut().milestones_reached = (1..=closed).collect();
        g.sim.state_mut().sprints.done.clear();
        let entries: Vec<_> = look(&mut g).build_menu.unwrap().columns.into_iter().flat_map(|c| c.entries).collect();
        let listed: Vec<_> = entries.iter().map(|e| e.ty).collect();
        assert!(before.iter().all(|ty| listed.contains(ty)), "round {closed}");
        // what is new was not to be had the moment it came in sight
        assert!(closed == 0 || entries.iter().all(|e| before.contains(&e.ty) || !e.unlocked), "round {closed}");
        before = listed;
    }
    assert_eq!(before, menu_order());
}

#[test]
fn pointing_at_a_building_shows_its_card() {
    let mut g = Game::new(Start::Tutorial(1));
    run(&mut g, Command::ToggleBuildMenu);
    for ty in all_types() {
        run(&mut g, Command::Hover(ty));
        let card = look(&mut g).build_menu.unwrap().card;
        assert!(!card.title.is_empty() && !card.summary.is_empty() && card.icon.is_some(), "{card:?}");
        assert!(card.facts.iter().any(|(what, much)| what == "Cost" && much.starts_with('$')), "{card:?}");
        if ty.machine().is_some() {
            assert!(!card.needs.is_empty() && !card.makes.is_empty(), "{card:?}");
        }
        assert_eq!(card.locked.is_empty(), g.sim.buildable_types().contains(&ty), "{card:?}");
    }
}

#[test]
fn the_hotbar_fills_itself_and_the_menu_reassigns_it() {
    let mut g = Game::new(Start::Tutorial(1));
    assert_eq!(g.hotbar().len(), 11);
    let filled = g.hotbar().iter().flatten().count();
    assert_eq!(filled, g.sim.buildable_types().len(), "everything buildable has a slot");
    assert_eq!(g.hotbar()[1], Some(EntityType::Belt));
    // what unlocks later takes the next free slots, without moving the rest
    let before = g.hotbar();
    run(&mut g, Command::SkipTutorial);
    frame(&mut g, Input::default());
    assert_eq!(g.hotbar()[..=filled], before[..=filled]);
    assert!(g.hotbar().iter().flatten().count() > filled);

    // point at one in the menu and press a number
    run(&mut g, Command::ToggleBuildMenu);
    run(&mut g, Command::Hover(DOCK));
    run(&mut g, Command::Slot(1));
    assert_eq!(g.hotbar()[1], Some(DOCK));
    assert_eq!(g.hotbar().iter().filter(|s| **s == Some(DOCK)).count(), 1, "it moved");
    assert!(g.hotbar().contains(&Some(EntityType::Belt)), "and swapped with the belt");
    assert_eq!(g.panel, Some(Panel::Build));
    // a locked one gets no slot
    run(&mut g, Command::Hover(GENERATOR));
    run(&mut g, Command::Slot(1));
    assert_eq!(g.hotbar()[1], Some(DOCK));
    // with the menu closed the number picks it again
    run(&mut g, Command::Close);
    run(&mut g, Command::Slot(1));
    assert_eq!(g.hand, Some(DOCK));
}

#[test]
fn next_and_previous_walk_the_filled_slots_and_the_hand() {
    let mut g = Game::new(Start::Tutorial(1));
    let filled = g.hotbar().iter().flatten().count();
    for _ in 0..filled {
        run(&mut g, Command::NextSlot);
        assert!(g.hand.is_some());
    }
    run(&mut g, Command::NextSlot);
    assert_eq!(g.hand, None, "free slots are skipped");
    run(&mut g, Command::PrevSlot);
    assert_eq!(g.slot(), filled);
}

#[test]
fn loading_a_save_keeps_the_hotbar() {
    let mut g = Game::new(Start::Sandbox(1));
    let mut store = Memory::default();
    run(&mut g, Command::ToggleBuildMenu);
    run(&mut g, Command::Hover(GENERATOR));
    run(&mut g, Command::Slot(1));
    let bar = g.hotbar();
    g.frame(&Input { dt: 0.05, commands: vec![Command::Save, Command::Menu(Act::SaveTo(1)), Command::Load, Command::Menu(Act::Load(Place::Slot(1)))], ..Input::default() }, &mut store);
    assert_eq!(g.hotbar(), bar);
    assert_eq!(g.panel, None);
}

// ---- hologram ----

#[test]
fn the_hologram_shows_free_and_taken_cells_and_names_the_obstacle() {
    let mut g = Game::new(Start::Sandbox(1));
    stand(&mut g, 30.5, 30.5);
    run(&mut g, Command::Hold(RECEPTION));
    let holo = hologram(&mut g).expect("aims at the floor");
    assert!(holo.ok && holo.cells.iter().all(|c| c.1));
    assert!(!holo.files.is_empty() && !holo.ports.is_empty());
    let (x, y) = g.target.anchor.unwrap();
    // something small on one corner of it
    put(&mut g, EntityType::Belt, x, y);
    frame(&mut g, Input::default());
    let holo = hologram(&mut g).unwrap();
    assert!(!holo.ok);
    assert_eq!(holo.cells.iter().filter(|c| !c.1).count(), 1);
    assert!(holo.cells.len() > 1);
    let text = look(&mut g).target;
    assert!(text.contains("In the way: Belt"), "{text}");
    // a click builds nothing and says why
    let n = g.sim.state().entities.len();
    click(&mut g);
    assert_eq!(g.sim.state().entities.len(), n);
    assert!(g.notice.as_ref().unwrap().0.contains("Belt"));
}

#[test]
fn aiming_at_a_building_with_one_in_hand_says_it_is_taken() {
    let mut g = Game::new(Start::Sandbox(1));
    put(&mut g, RECEPTION, 30, 28);
    run(&mut g, Command::Hold(TRASH));
    stand(&mut g, 31.0, 30.4);
    g.player.pitch = 0.0;
    frame(&mut g, Input::default());
    assert!(!hologram(&mut g).expect("still drawn").ok);
    assert!(g.target.blocked.as_ref().unwrap().contains("Reception"));
    let n = g.sim.state().entities.len();
    click(&mut g);
    assert_eq!(g.sim.state().entities.len(), n);
}

#[test]
fn the_hologram_says_when_you_stand_there_or_cannot_pay() {
    let mut g = Game::new(Start::Tutorial(1));
    stand(&mut g, 30.5, 30.5);
    g.player.pitch = -1.4;
    run(&mut g, Command::Hold(RECEPTION));
    assert!(g.target.blocked.as_ref().unwrap().contains("You are standing there"));
    assert!(g.target.cells.iter().any(|c| !c.1));
    g.player.pitch = -0.35;
    g.sim.state_mut().company.cash = 1.0;
    frame(&mut g, Input::default());
    let why = g.target.blocked.clone().unwrap();
    assert!(why.contains("Not enough cash") && why.contains("you have $1"), "{why}");
}

#[test]
fn belts_and_lines_have_holograms_and_the_map_view_has_none() {
    let mut g = Game::new(Start::Sandbox(1));
    stand(&mut g, 30.5, 30.5);
    for ty in [EntityType::Belt, POWER] {
        run(&mut g, Command::Hold(ty));
        let h = hologram(&mut g).unwrap();
        assert!(h.ok && !h.files.is_empty() && h.cells.len() == 1);
    }
    run(&mut g, Command::ToggleView);
    assert_eq!(g.view, View::Overhead);
    assert_eq!(hologram(&mut g), None);
}

// ---- dismantle ----

#[test]
fn dismantle_mode_shows_the_refund_pays_it_and_z_undoes() {
    let mut g = Game::new(Start::Tutorial(1));
    let id = put(&mut g, RECEPTION, 10, 5);
    let paid = g.sim.entity(id).unwrap().paid().unwrap();
    stand(&mut g, 11.0, 7.4);
    assert_eq!(g.target.entity, Some(id));
    let hand = highlight(&g).unwrap();
    assert!(hand.dismantle.is_none() && !hand.ports.is_empty(), "the hand shows the ports and no box");
    run(&mut g, Command::Hold(TRASH)); // locked: nothing in hand
    run(&mut g, Command::Hold(RECEPTION));
    run(&mut g, Command::ToggleDismantle);
    assert!(g.dismantling && g.hand.is_none(), "the tool replaces what was in hand");
    assert!(highlight(&g).unwrap().dismantle.is_some());
    let text = look(&mut g).target;
    let back = autonation_sim::cash::money(paid);
    assert!(text.starts_with("Dismantle Reception") && text.contains(&format!("{back} back")), "{text}");
    let cash = g.sim.state().company.cash;
    click(&mut g);
    assert!(g.sim.entity(id).is_none());
    assert_eq!(g.sim.state().company.cash, cash + paid);
    assert!(g.notice.as_ref().unwrap().0.contains(&back));
    run(&mut g, Command::Undo);
    assert!(g.sim.entity(id).is_some());
    assert_eq!(g.sim.state().company.cash, cash);
}

#[test]
fn right_click_puts_the_tool_away_and_never_removes() {
    let mut g = Game::new(Start::Sandbox(1));
    let id = put(&mut g, RECEPTION, 30, 28);
    stand(&mut g, 31.0, 30.4);
    let right = || Input { secondary_pressed: true, ..Input::default() };
    run(&mut g, Command::Hold(TRASH));
    frame(&mut g, right());
    assert_eq!(g.hand, None);
    run(&mut g, Command::ToggleDismantle);
    frame(&mut g, right());
    assert!(!g.dismantling);
    frame(&mut g, right());
    frame(&mut g, Input::default());
    assert!(g.sim.entity(id).is_some());
    // choosing something to build also ends the mode
    run(&mut g, Command::ToggleDismantle);
    run(&mut g, Command::Slot(1));
    assert!(!g.dismantling && g.hand.is_some());
}

#[test]
fn a_held_click_sweeps_up_a_belt_but_not_the_machine_beside_it() {
    let mut g = Game::new(Start::Sandbox(1));
    stand(&mut g, 30.5, 30.5);
    let (x, y) = g.target.cell.unwrap();
    for i in 0..4 {
        put(&mut g, EntityType::Belt, x + i, y);
    }
    let trash = put(&mut g, TRASH, x + 4, y);
    run(&mut g, Command::ToggleDismantle);
    frame(&mut g, Input { primary_pressed: true, primary_held: true, ..Input::default() });
    for _ in 0..25 {
        g.player.feet.x += 0.2 * CELL;
        frame(&mut g, Input { primary_held: true, ..Input::default() });
    }
    let left: Vec<u32> = g.sim.state().entities.keys().copied().collect();
    assert_eq!(left, [trash]);
    // one gesture, one undo
    run(&mut g, Command::Undo);
    assert_eq!(g.sim.state().entities.len(), 5);
}

#[test]
fn rotate_picks_the_line_under_a_belt_in_dismantle_mode() {
    let mut g = Game::new(Start::Sandbox(1));
    stand(&mut g, 30.5, 30.5);
    let (x, y) = g.target.cell.unwrap();
    let belt = put(&mut g, EntityType::Belt, x, y);
    let line = put(&mut g, POWER, x, y);
    run(&mut g, Command::ToggleDismantle);
    assert_eq!(g.target.entity, Some(belt));
    assert!(look(&mut g).target.contains("R: the other thing"));
    run(&mut g, Command::Rotate);
    assert_eq!(g.target.entity, Some(line));
    click(&mut g);
    assert!(g.sim.entity(line).is_none());
    assert!(g.sim.entity_at(x, y, Layer::Building).is_some(), "the belt stays");
}

// ---- machine panel ----

/// Stand in front of an office on the sample Garage line and open it.
fn open_office() -> (Game, u32) {
    let mut g = Game::new(Start::Garage);
    g.sim.run(1500);
    let office = g.sim.state().entities.values().filter_map(|e| e.as_machine()).find(|m| m.ty == MachineType::Office).unwrap().clone();
    g.panel = Some(Panel::Machine(office.id));
    (g, office.id)
}

#[test]
fn e_opens_the_machine_aimed_at_and_closes_it() {
    let mut g = Game::new(Start::Sandbox(1));
    let id = put(&mut g, RECEPTION, 30, 28);
    stand(&mut g, 31.0, 30.4);
    run(&mut g, Command::Interact);
    assert_eq!(g.panel, Some(Panel::Machine(id)));
    let h = look(&mut g);
    assert_eq!(h.machine.as_ref().unwrap().title, "Reception");
    assert!(h.inspector.is_none() && h.target.is_empty(), "the panel says it all");
    // no walking or building behind it
    let feet = g.player.feet;
    frame(&mut g, Input { wish: Vec2::new(0.0, -1.0), primary_pressed: true, ..Input::default() });
    assert_eq!(g.player.feet, feet);
    run(&mut g, Command::Interact);
    assert_eq!(g.panel, None);
    // belts have no panel
    let mut g = Game::new(Start::Sandbox(1));
    stand(&mut g, 30.5, 30.5);
    let (x, y) = g.target.cell.unwrap();
    put(&mut g, EntityType::Belt, x, y);
    frame(&mut g, Input::default());
    run(&mut g, Command::Interact);
    assert_eq!(g.panel, None);
}

#[test]
fn the_panel_shows_status_progress_needs_makes_and_stock() {
    let (mut g, _) = open_office();
    let mut seen = Vec::new();
    for _ in 0..40 {
        frame(&mut g, Input::default());
        let p = look(&mut g).machine.unwrap();
        assert!(!p.status.is_empty() && !p.summary.is_empty());
        assert!(p.needs.iter().any(|l| l.name.starts_with("Designed stories") && l.detail.contains("/min") && l.icon.is_some()), "{:?}", p.needs);
        assert!(p.makes.iter().any(|l| l.name == "Code blocks"), "{:?}", p.makes);
        assert!(p.holds.iter().any(|l| l.count.contains(" / ") && !l.ready) && p.holds.iter().any(|l| l.ready), "{:?}", p.holds);
        assert!(p.holds.iter().all(|l| (0.0..=1.0).contains(&l.fill)), "{:?}", p.holds);
        seen.push(p.progress.expect("an office runs cycles").0);
    }
    assert!(seen.windows(2).any(|w| w[1] > w[0]), "it moves: {seen:?}");
}

#[test]
fn every_building_has_a_panel_and_an_idle_one_says_what_is_missing() {
    let mut g = Game::new(Start::Sandbox(1));
    let mut spots = (0..5).flat_map(|row| (0..8).map(move |col| (23 + col * 4, row * 4)));
    for (i, m) in MachineType::ALL.into_iter().filter(|&m| !building(m).small).enumerate() {
        let id = match building(m).link {
            None => {
                let (x, y) = spots.next().expect("room in the hall");
                put(&mut g, m.into(), x, y)
            }
            // an exit comes with its entrance, which was placed just before it
            Some(link) if !link.entrance => g.sim.state().next_id - 1,
            // lifts and risers in the hall, bridges and trunk lines at the second floor's east wall
            Some(link) if link.routes.contains(&LinkRoute::Floors) => put(&mut g, m.into(), 24 + i as i32 % 8, 19),
            Some(_) => put(&mut g, m.into(), 54, LEVEL_ROWS + i as i32 % 8),
        };
        assert_eq!(g.sim.entity(id).unwrap().ty(), m.into());
        frame(&mut g, Input::default());
        g.panel = Some(Panel::Machine(id));
        let p = look(&mut g).machine.unwrap_or_else(|| panic!("{m:?}"));
        assert!(!p.needs.is_empty() && !p.makes.is_empty(), "{m:?}");
        if m == MachineType::Server {
            assert_ne!(p.tone, Tone::Good);
            assert!(p.needs.iter().any(|l| l.name == "Power" && l.detail.contains("not connected") && l.tone == Tone::Bad), "{:?}", p.needs);
        }
    }
}

#[test]
fn the_panel_buttons_act_on_its_machine_wherever_the_crosshair_is() {
    let (mut g, id) = open_office();
    g.hand = Some(TRASH);
    g.player.pitch = 1.0; // looking at the sky
    let dir = g.sim.entity(id).unwrap().dir();
    let press = |g: &mut Game, find: &str| {
        let b = look(g).machine.unwrap().buttons.into_iter().find(|b| b.label.contains(find)).unwrap_or_else(|| panic!("no {find}"));
        assert!(b.enabled, "{find}");
        run(g, b.command);
        frame(g, Input::default());
    };
    press(&mut g, "Rotate");
    assert_eq!(g.sim.entity(id).unwrap().dir(), (dir + 1) % 4);
    let step = |g: &mut Game| ladder_view(g.sim.world(), id).unwrap().steps.iter().position(|s| s.current).unwrap();
    let at = step(&mut g);
    press(&mut g, "Automate");
    assert_eq!(step(&mut g), at + 1);
    // for good
    assert!(look(&mut g).machine.unwrap().buttons.iter().all(|b| !b.label.contains("Rehire")));
    press(&mut g, "Dismantle");
    assert!(g.sim.entity(id).is_none());
    assert_eq!(g.panel, None);
}

#[test]
fn the_panel_closes_when_its_machine_goes() {
    let mut g = Game::new(Start::Sandbox(1));
    stand(&mut g, 30.5, 30.5);
    run(&mut g, Command::Hold(TRASH));
    click(&mut g);
    run(&mut g, Command::Interact);
    assert!(matches!(g.panel, Some(Panel::Machine(_))));
    run(&mut g, Command::Undo);
    frame(&mut g, Input::default());
    assert_eq!(g.panel, None);
}

// ---- the manager ----

#[test]
fn a_manager_in_hand_counts_who_it_would_manage() {
    let mut g = Game::new(Start::Sandbox(1));
    stand(&mut g, 8.5, 6.5);
    g.hand = Some(MachineType::Manager.into());
    frame(&mut g, Input::default());
    let said = look(&mut g);
    assert!(said.target.contains("0 agents within its reach"), "{}", said.target);
    assert_eq!(said.target_tone, Tone::Warn);
    let (x, y) = g.target.anchor.unwrap();
    let coder = put(&mut g, MachineType::Coder.into(), x + 3, y);
    frame(&mut g, Input::default());
    assert!(look(&mut g).target.ends_with(": 1 agent within its reach"), "{}", look(&mut g).target);
    // built, both panels say it
    let boss = put(&mut g, MachineType::Manager.into(), x, y);
    g.hand = None;
    for (id, fact) in [(boss, ("Agents within its reach", "1")), (coder, ("Managed", "+0%"))] {
        g.panel = Some(Panel::Machine(id));
        let facts = look(&mut g).machine.unwrap().facts;
        let found = facts.iter().any(|(what, much)| (what.as_str(), much.as_str()) == fact);
        // without compute it manages nobody any faster, and the coder's panel leaves it out
        assert_eq!(found, id == boss, "{facts:?}");
    }
}

#[test]
fn a_training_run_starts_on_a_gpu_hall_too() {
    let mut g = Game::new(Start::Sandbox(1));
    g.sim.state_mut().milestones_reached = vec![1, 2];
    run(&mut g, Command::Train);
    assert!(g.sim.state().training.is_none(), "nothing to train on yet");
    put(&mut g, MachineType::GpuHall.into(), 25, 5);
    put(&mut g, EntityType::Line(LineType::ComputeLine), 27, 8);
    run(&mut g, Command::Train);
    assert!(g.sim.state().training.is_some());
}

// ---- the card beside the view: what a building does, takes and supplies ----

fn fact(h: &Hud, what: &str) -> Option<String> {
    h.inspector.as_ref()?.facts.iter().find(|(w, _)| w == what).map(|(_, much)| much.clone())
}

#[test]
fn the_card_of_the_building_in_hand_says_what_it_does_before_it_is_paid_for() {
    let mut g = Game::new(Start::Tutorial(1));
    stand(&mut g, 12.0, 8.0);
    assert!(look(&mut g).inspector.is_none());
    run(&mut g, Command::Hold(RECEPTION));
    let h = look(&mut g);
    let i = h.inspector.as_ref().expect("a card");
    assert_eq!((i.title.as_str(), i.summary.as_str()), ("Reception", building(MachineType::Reception).summary));
    assert!(fact(&h, "Cost").unwrap().starts_with('$'));
    assert_eq!(fact(&h, "Supplies").unwrap(), "Client requests, up to 15/min");
    assert_eq!(fact(&h, "Takes"), None, "it needs nothing");
}

#[test]
fn the_card_in_hand_stays_while_the_crosshair_passes_over_other_buildings() {
    let mut g = Game::new(Start::Sandbox(1));
    put(&mut g, TRASH, 30, 28);
    stand(&mut g, 30.5, 29.9);
    assert_eq!(look(&mut g).inspector.unwrap().title, "Trash");
    run(&mut g, Command::Hold(RECEPTION));
    assert!(g.target.entity.is_some());
    assert_eq!(look(&mut g).inspector.unwrap().title, "Reception");
    // a belt is led to machines, so those tell what they take
    run(&mut g, Command::Hold(EntityType::Belt));
    assert_eq!(look(&mut g).inspector.unwrap().title, "Trash");
}

#[test]
fn every_building_says_what_it_takes_and_supplies() {
    let mut g = Game::new(Start::Sandbox(1));
    stand(&mut g, 12.0, 8.0);
    for ty in all_types() {
        run(&mut g, Command::Hold(ty));
        let h = look(&mut g);
        let i = h.inspector.as_ref().unwrap();
        assert!(!i.summary.is_empty(), "{ty:?}");
        assert!(i.facts.iter().all(|(_, much)| !much.contains("port)") && !much.contains("othing")), "{:?}", i.facts);
        let Some(m) = ty.machine() else { continue };
        let def = building(m);
        // a trash and a manager hand nothing over; a trunk or a riser says what it carries
        let gives = def.output.is_some() || def.sells.is_some() || def.supplies.is_some() || def.routes || m == MachineType::ShipIt;
        assert!(!gives || fact(&h, "Supplies").is_some(), "{ty:?}: {:?}", i.facts);
        assert!(def.input.is_none() || fact(&h, "Takes").is_some(), "{ty:?}: {:?}", i.facts);
    }
}

#[test]
fn a_building_aimed_at_says_what_it_takes_and_supplies() {
    let mut g = Game::new(Start::Sandbox(1));
    let aimed = |g: &mut Game, ty: MachineType, x: i32| {
        put(g, ty.into(), x, 28);
        stand(g, x as f32 + 1.0, 30.6);
        let h = look(g);
        assert_eq!(h.inspector.as_ref().unwrap().title, building(ty).name);
        assert!(fact(&h, "Speed").is_some());
        (fact(&h, "Takes"), fact(&h, "Supplies"))
    };
    let some = |s: &str| Some(s.to_string());
    assert_eq!(aimed(&mut g, MachineType::ProductStudio, 30), (some("Code blocks, up to 60/min"), some("Features, up to 12/min")));
    // several things, one a line, and who has to be there
    assert_eq!(aimed(&mut g, MachineType::DemoRoom, 34), (some("Features, up to 12/min\nSomebody hired"), some("Accepted features, up to 12/min")));
    // what it supplies right now: nothing without power
    assert_eq!(aimed(&mut g, MachineType::Server, 38), (None, some("Compute, 0 tok/s")));
    assert_eq!(aimed(&mut g, MachineType::ShipIt, 42), (some("Any product, as many as arrive"), some("Cash and valuation")));
}

// ---- recipes ----

#[test]
fn the_panel_sets_a_building_to_another_recipe() {
    let mut g = Game::new(Start::Sandbox(1));
    let id = put(&mut g, MachineType::ProductStudio.into(), 30, 30);
    g.panel = Some(Panel::Machine(id));
    let panel = |g: &mut Game| hud(g, false).machine.unwrap();
    let choice = panel(&mut g).choice.unwrap();
    assert_eq!(choice.title, autonation_client::machine_panel::RECIPES);
    let labels: Vec<_> = choice.buttons.iter().map(|b| b.label.as_str()).collect();
    assert_eq!(labels, ["Feature", "Integration", "App", "Platform", "Lean feature", "Big release", "Monolith", "Webhook", "Thick manual", "Trust us"]);
    assert_eq!(choice.buttons[1].detail, "From code blocks and data");
    let before = panel(&mut g).summary;
    run(&mut g, choice.buttons[2].command.clone());
    frame(&mut g, Input::default());
    let now = panel(&mut g);
    assert_ne!(now.summary, before);
    assert!(now.makes[0].name.contains("Apps"), "{:?}", now.makes);
    assert!(now.needs.iter().any(|r| r.name.contains("Integrations")), "{:?}", now.needs);
    let on: Vec<_> = now.choice.unwrap().buttons.into_iter().filter(|b| b.weight == Weight::Primary).map(|b| b.label).collect();
    assert_eq!(on, ["App"]);
}

#[test]
fn a_recipe_of_a_later_round_is_only_counted() {
    let mut g = Game::new(Start::Tutorial(1));
    g.sim.queue(ActionKind::SkipTutorial);
    let id = put(&mut g, MachineType::ProductStudio.into(), 8, 6);
    g.panel = Some(Panel::Machine(id));
    let shown = |g: &mut Game| {
        let p = hud(g, false).machine.unwrap();
        (p.choice.unwrap().buttons.into_iter().map(|b| b.label).collect::<Vec<_>>(), p.later)
    };
    assert_eq!(shown(&mut g), (vec!["Feature".to_string()], Some("3 more later".to_string())));
    g.sim.state_mut().milestones_reached = vec![1, 2, 3];
    assert_eq!(shown(&mut g), (["Feature", "Integration", "App"].map(String::from).to_vec(), Some("1 more later".to_string())));
    g.sim.state_mut().milestones_reached = vec![1, 2, 3, 4];
    assert_eq!(shown(&mut g).1, None);
}
