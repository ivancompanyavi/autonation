//! What the founder carries: the long tape, scooter, laptop, copy machine, drone and company car.

use autonation_client::gear::{Copier, Gear, owns, scooter};
use autonation_client::hud::{Hud, Tone, hud};
use autonation_client::keys::{Bind, Keys};
use autonation_client::models::CELL;
use autonation_client::player::{RIDE_SPEED, Player};
use autonation_client::room::{self, Deeds};
use autonation_client::saves::Memory;
use autonation_client::scene::{highlight, hologram};
use autonation_client::{Command, Game, Input, Panel, Start, View};
use autonation_sim::{ActionKind, EntityType, MachineType};
use glam::{Vec2, Vec3};

const TRASH: EntityType = EntityType::Machine(MachineType::Trash);

fn frame(g: &mut Game, input: Input) {
    g.frame(&Input { dt: 0.05, pointer_locked: g.view == View::Walk, ..input }, &mut Memory::default());
}

fn run(g: &mut Game, c: Command) {
    frame(g, Input { commands: vec![c], ..Input::default() });
}

fn click(g: &mut Game, pointer: Option<(Vec2, f32)>) {
    frame(g, Input { primary_pressed: true, primary_held: true, pointer, ..Input::default() });
    frame(g, Input { pointer, ..Input::default() });
}

fn look(g: &mut Game) -> Hud {
    hud(g, false)
}

/// Stand at cell (x, y), looking north and down.
fn stand(g: &mut Game, x: f32, y: f32, pitch: f32) {
    g.player = Player::at(Vec3::new(x * CELL, 0.0, y * CELL), 0.0, pitch);
    frame(g, Input::default());
}

fn put(g: &mut Game, ty: EntityType, x: i32, y: i32) -> u32 {
    let next = g.sim.state().next_id;
    g.sim.queue(ActionKind::Place { ty, x, y, dir: Some(1), model: None, tier: None });
    g.sim.apply_pending();
    assert!(g.sim.entity(next).is_some(), "placed {ty:?}");
    next
}

#[test]
fn a_company_has_no_gear_yet_and_is_told_so() {
    let mut g = Game::new(Start::Tutorial(1));
    assert!(Gear::ALL.iter().all(|&gear| !owns(&g, gear)));
    for gear in [Gear::Scooter, Gear::Laptop, Gear::CopyMachine, Gear::CompanyCar] {
        run(&mut g, Command::Use(gear));
        assert_eq!((g.panel, g.riding, g.copier.is_some()), (None, false, false));
        assert!(look(&mut g).notice.unwrap().contains(gear.name()));
    }
    g.all_keys = true;
    assert!(look(&mut g).keys.iter().all(|k| k.title != "Gear"), "keys for what one doesn't have only confuse");
    // the map is only to look at
    g.all_keys = false;
    run(&mut g, Command::ToggleView);
    run(&mut g, Command::Hold(EntityType::Belt));
    frame(&mut g, Input { pointer: Some((Vec2::ZERO, 1.6)), ..Input::default() });
    assert_eq!(g.target.cell, None);
}

#[test]
fn the_long_tape_reaches_twice_as_far_with_belts_and_lines_only() {
    let reach = |start: Start, hand: Option<EntityType>| {
        let mut g = Game::new(start);
        // the crosshair meets the floor about 45 m away
        let at = Vec3::new(20.0, 0.0, 30.0);
        g.player = Player::at(at, -std::f32::consts::FRAC_PI_2, -(1.7f32 / 45.0).atan());
        g.hand = hand;
        frame(&mut g, Input::default());
        g.target.cell
    };
    assert!(reach(Start::Sandbox(1), Some(EntityType::Belt)).is_some());
    assert_eq!(reach(Start::Sandbox(1), Some(TRASH)), None);
    assert_eq!(reach(Start::Sandbox(1), None), None);
    assert_eq!(reach(Start::Tutorial(1), Some(EntityType::Belt)), None);
}

#[test]
fn the_scooter_gathers_speed_and_stops_at_walls() {
    let mut p = Player::at(Vec3::new(130.0, 0.0, 88.0), -std::f32::consts::FRAC_PI_2, 0.0);
    let mut fastest = 0.0f32;
    for i in 0..60 {
        let was = p.feet;
        p.ride(1.0 / 60.0, Vec2::Y, false, Deeds::ALL, |_, _| None);
        let speed = p.feet.distance(was) * 60.0;
        if i == 0 {
            assert!(speed < RIDE_SPEED / 2.0, "it starts gently");
        }
        fastest = fastest.max(speed);
    }
    assert!((fastest - RIDE_SPEED).abs() < 0.5, "{fastest}");
    // at slow frames too, it never comes out on the other side of a wall
    let garage = &room::campus().rooms[0];
    let mut p = Player::at(Vec3::new(20.0, 0.0, 24.0), 0.3, 0.0);
    for i in 0..400 {
        p.yaw += 0.07 * (i % 5) as f32;
        p.ride(0.05, Vec2::Y, false, Deeds::of(Game::new(Start::Tutorial(1)).sim.state()), |_, _| None);
        assert!(!room::blocked(Vec2::new(p.feet.x, p.feet.z), p.feet.y, 0.3, Deeds::ALL), "in a wall at {}", p.feet);
        if !garage.holds(p.feet + Vec3::Y) {
            break;
        }
    }
}

/// The web build leaves the library's models behind and has the scooter: were it one of them, it would never load.
#[test]
fn the_scooter_is_no_model_of_the_library() {
    assert!(autonation_client::library::card(autonation_client::gear::SCOOTER).is_none());
}

#[test]
fn the_scooter_is_got_on_and_off_and_shows() {
    let mut g = Game::new(Start::Sandbox(1));
    assert_eq!(scooter(&g), None);
    run(&mut g, Command::Use(Gear::Scooter));
    assert!(g.riding && scooter(&g).is_some());
    let from = g.player.feet;
    for _ in 0..10 {
        frame(&mut g, Input { wish: Vec2::NEG_Y, ..Input::default() });
    }
    assert!(g.player.feet.distance(from) > 5.0);
    run(&mut g, Command::Use(Gear::Scooter));
    assert!(!g.riding);
    let mut g = Game::new(Start::Agency);
    run(&mut g, Command::Use(Gear::Scooter));
    assert!(!g.riding, "not between the desks");
}

#[test]
fn the_laptop_lists_every_building_and_opens_it_from_anywhere() {
    let mut g = Game::new(Start::Products);
    let machines = g.sim.state().entities.values().filter(|e| e.as_machine().is_some()).count();
    run(&mut g, Command::Use(Gear::Laptop));
    let (title, sections) = look(&mut g).list.expect("open");
    assert_eq!(title, "Laptop");
    let cards: Vec<_> = sections.iter().flat_map(|s| &s.buttons).collect();
    assert_eq!(cards.len(), machines);
    let far = cards.last().unwrap().command.clone();
    run(&mut g, far.clone());
    let Some(Panel::Machine(id)) = g.panel else { panic!("no panel") };
    assert_eq!(far, Command::OpenMachine(id));
    assert!(look(&mut g).machine.is_some());
    // closing it goes back to the list, and closing that to the game
    run(&mut g, Command::Interact);
    assert_eq!(g.panel, Some(Panel::Laptop));
    run(&mut g, Command::Close);
    assert_eq!(g.panel, None);
}

#[test]
fn the_laptop_puts_what_is_stuck_first() {
    let mut g = Game::new(Start::Garage);
    let lost: Vec<(i32, i32)> = g.sim.state().entities.values().filter(|e| e.ty() == EntityType::Belt).map(|e| (e.x(), e.y())).collect();
    for (x, y) in lost {
        g.sim.queue(ActionKind::Remove { x, y, layer: None });
    }
    g.sim.run(20 * 120);
    run(&mut g, Command::Use(Gear::Laptop));
    let (_, sections) = look(&mut g).list.unwrap();
    assert_eq!(sections[0].title, "Somebody should look at these");
    assert!(sections[0].buttons.iter().all(|b| b.badge == "Stopped" && b.badge_tone == Tone::Bad && !b.detail.is_empty()));
}

#[test]
fn the_car_stops_where_one_can_stand_and_only_where_we_may_go() {
    let mut g = Game::new(Start::Sandbox(1));
    run(&mut g, Command::Use(Gear::CompanyCar));
    let all: Vec<Command> = look(&mut g).list.unwrap().1[0].buttons.iter().map(|b| b.command.clone()).collect();
    assert!(all.len() >= 7);
    for c in all {
        g.player = Player::at(Vec3::new(60.0, 0.0, 60.0), 0.0, 0.0);
        g.panel = Some(Panel::Car);
        run(&mut g, c.clone());
        assert_eq!(g.panel, None);
        let feet = g.player.feet;
        assert!(room::open_to(feet, g.deeds()) && room::within(Vec2::new(feet.x, feet.z), 0.35), "{c:?} at {feet}");
        assert!(feet.distance(Vec3::new(60.0, 0.0, 60.0)) > 5.0);
        // and there is room to walk on
        for _ in 0..20 {
            frame(&mut g, Input { wish: Vec2::Y, ..Input::default() });
        }
        assert!(g.player.feet.distance(feet) > 2.0, "{c:?} faces a wall");
    }
    // a company without the hall has fewer stops
    let mut poor = Game::new(Start::Tutorial(1));
    poor.sim.state_mut().campaign = false;
    let some = |g: &mut Game| {
        run(g, Command::Use(Gear::CompanyCar));
        look(g).list.unwrap().1[0].buttons.len()
    };
    let mut rich = Game::new(Start::Sandbox(1));
    assert!(some(&mut poor) <= some(&mut rich));
}

/// Two bins with a belt between them.
fn little_line(g: &mut Game) -> usize {
    put(g, TRASH, 6, 6);
    put(g, EntityType::Belt, 7, 6);
    put(g, TRASH, 8, 6);
    g.sim.state().entities.len()
}

#[test]
fn the_copy_machine_takes_two_corners_and_lays_as_often_as_one_likes() {
    let mut g = Game::new(Start::Sandbox(1));
    let before = little_line(&mut g);
    // one step back from the line, at each end of it
    stand(&mut g, 6.5, 8.0, -0.28);
    run(&mut g, Command::Use(Gear::CopyMachine));
    assert_eq!(g.copier, Some(Copier::Ready));
    assert_eq!(g.target.cell, Some((6, 6)));
    assert_eq!(look(&mut g).target, "Copy from this corner");
    assert_eq!(highlight(&g), None);
    click(&mut g, None);
    stand(&mut g, 8.5, 8.0, -0.28);
    assert_eq!(look(&mut g).target, "Copy 2 buildings and 1 belt");
    click(&mut g, None);
    assert!(matches!(g.copier, Some(Copier::Holding(_))));
    assert_eq!(look(&mut g).target_tone, Tone::Bad, "it is still over the line itself");
    click(&mut g, None);
    assert_eq!(g.sim.state().entities.len(), before, "nothing of it is laid");
    for x in [12.5, 17.5] {
        stand(&mut g, x, 8.0, -0.28);
        assert_eq!((look(&mut g).target.as_str(), look(&mut g).target_tone), ("Lay 2 buildings and 1 belt", Tone::Good));
        assert_eq!(hologram(&mut g).unwrap().files.len(), 3);
        click(&mut g, None);
    }
    assert_eq!(g.sim.state().entities.len(), 3 * before);
    run(&mut g, Command::Undo);
    assert_eq!(g.sim.state().entities.len(), 2 * before, "one undo a copy");
    // turned, it goes the other way
    run(&mut g, Command::Rotate);
    let Some(Copier::Holding(c)) = &g.copier else { panic!() };
    assert_eq!((c.width, c.height), (1, 3));
    // right click: something else to copy, then away
    frame(&mut g, Input { secondary_pressed: true, ..Input::default() });
    assert_eq!(g.copier, Some(Copier::Ready));
    frame(&mut g, Input { secondary_pressed: true, ..Input::default() });
    assert_eq!(g.copier, None);
}

#[test]
fn another_tool_puts_the_copy_machine_away() {
    let mut g = Game::new(Start::Sandbox(1));
    for c in [Command::Hold(TRASH), Command::ToggleDismantle, Command::Slot(1), Command::Close] {
        g.copier = Some(Copier::Ready);
        run(&mut g, c);
        assert_eq!((g.copier.clone(), g.menu.is_some()), (None, false));
        run(&mut g, Command::Slot(0));
    }
}

#[test]
fn the_drone_builds_opens_and_dismantles_from_the_map() {
    let mut g = Game::new(Start::Sandbox(1));
    run(&mut g, Command::ToggleView);
    g.overhead.focus = Vec3::new(8.5 * CELL, 0.0, 6.5 * CELL);
    g.overhead.yaw = 0.0;
    g.overhead.pitch = 1.1;
    g.overhead.distance = 60.0;
    let middle = Some((Vec2::ZERO, 1.6));
    run(&mut g, Command::Hold(TRASH));
    frame(&mut g, Input { pointer: middle, ..Input::default() });
    assert_eq!((g.target.cell, g.target.anchor), (Some((8, 6)), Some((8, 6))));
    assert!(hologram(&mut g).unwrap().ok);
    click(&mut g, middle);
    let id = g.sim.entity_at(8, 6, autonation_sim::Layer::Building).expect("built").id();
    // the pointer to the right is a cell to the right
    frame(&mut g, Input { pointer: Some((Vec2::new(0.3, 0.0), 1.6)), ..Input::default() });
    assert!(g.target.cell.unwrap().0 > 8);
    // an empty hand opens what it clicks on
    run(&mut g, Command::Slot(0));
    click(&mut g, middle);
    assert_eq!(g.panel, Some(Panel::Machine(id)));
    run(&mut g, Command::Close);
    run(&mut g, Command::ToggleDismantle);
    click(&mut g, middle);
    assert!(g.sim.entity(id).is_none());
    // off the screen it points at nothing
    frame(&mut g, Input::default());
    assert_eq!(g.target.cell, None);
}

#[test]
fn no_two_keys_of_the_gear_are_in_each_others_way() {
    let keys = Keys::default();
    for b in [Bind::Scooter, Bind::Laptop, Bind::CopyMachine, Bind::CompanyCar, Bind::DroneMenu, Bind::Dismantle] {
        assert_eq!(keys.conflicts(b), vec![], "{b:?}");
    }
}
