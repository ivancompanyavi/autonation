//! Laying belts and lines from a start to an end, and the filter splitter's choice, headless.

use autonation_client::hud::{Tone, Weight, hud};
use autonation_client::models::CELL;
use autonation_client::run::{Aim, Cell, Run, plan};
use autonation_client::scene::{hologram, items};
use autonation_client::{Command, Game, Input, Panel, Start, Storage};
use autonation_sim::cash::price_of;
use autonation_sim::{ActionKind, Dir, Entity, EntityType, ItemKind, Layer, LineType, MachineType, Sim};
use glam::{Vec2, Vec3};

struct NoSaves;

impl Storage for NoSaves {
    fn read(&self) -> Option<String> {
        None
    }
    fn write(&mut self, _: &str) -> bool {
        false
    }
}

const BELT: EntityType = EntityType::Belt;
const POWER: EntityType = EntityType::Line(LineType::PowerLine);
const N: Dir = 0;
const E: Dir = 1;
const S: Dir = 2;

fn frame(g: &mut Game, input: Input) {
    g.frame(&Input { dt: 0.05, pointer_locked: true, ..input }, &mut NoSaves);
}

fn command(g: &mut Game, c: Command) {
    frame(g, Input { commands: vec![c], ..Input::default() });
}

/// Look at the middle of a cell's floor from two cells south of it.
fn look_at(g: &mut Game, (x, y): Cell) {
    let spot = Vec3::new((x as f32 + 0.5) * CELL, 0.0, (y as f32 + 0.5) * CELL);
    g.player.feet = spot + Vec3::Z * 2.0 * CELL;
    g.player.yaw = 0.0;
    g.player.pitch = -(g.player.eye().y / (2.0 * CELL)).atan();
    frame(g, Input::default());
    assert_eq!(g.target.cell, Some((x, y)));
}

fn click(g: &mut Game) {
    frame(g, Input { primary_pressed: true, primary_held: true, ..Input::default() });
    frame(g, Input::default());
}

fn lay(g: &mut Game, from: Cell, to: Cell) {
    look_at(g, from);
    click(g);
    look_at(g, to);
    click(g);
}

fn put(sim: &mut Sim, ty: impl Into<EntityType>, x: i32, y: i32, dir: Dir) -> u32 {
    let (ty, next) = (ty.into(), sim.state().next_id);
    sim.queue(ActionKind::Place { ty, x, y, dir: Some(dir), model: None, tier: None });
    sim.apply_pending();
    assert!(sim.entity(next).is_some(), "placed {ty:?}");
    next
}

fn sandbox() -> Sim {
    Start::Sandbox(1).sim()
}

fn aim((x, y): Cell) -> Aim {
    Aim { cell: (x, y), at: Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * CELL }
}

fn planned(sim: &mut Sim, ty: EntityType, from: Cell, to: Cell, dir: Dir) -> Run {
    plan(sim.world(), ty, 0, aim(from), Some(aim(to)), dir)
}

fn belts(sim: &Sim) -> usize {
    sim.state().entities.values().filter(|e| matches!(e, Entity::Belt(_))).count()
}

// ---- the tool ----

#[test]
fn two_clicks_lay_a_belt_and_one_undo_takes_it_back() {
    let mut g = Game::new(Start::Sandbox(1));
    command(&mut g, Command::Hold(BELT));
    look_at(&mut g, (30, 30));
    assert_eq!(hud(&mut g, false).target, "Start a belt here");
    click(&mut g);
    assert_eq!(belts(&g.sim), 0, "the first click only picks the start");
    look_at(&mut g, (34, 33));
    let run = g.target.run.clone().unwrap();
    // east first, as the tool faces, then south
    let cells: Vec<Cell> = run.pieces.iter().map(|p| p.0).collect();
    assert_eq!(cells, [(30, 30), (31, 30), (32, 30), (33, 30), (34, 30), (34, 31), (34, 32), (34, 33)]);
    let h = hologram(&mut g).unwrap();
    assert!(h.ok && h.files.len() == 8 && h.cells.len() == 8 && h.ports.len() == 1);
    assert_eq!(hud(&mut g, false).target, "Lay 8 belts");
    // R: the other corner
    command(&mut g, Command::Rotate);
    assert_eq!(g.target.run.as_ref().unwrap().pieces[1].0, (30, 31));
    click(&mut g);
    assert_eq!(belts(&g.sim), 8);
    assert_eq!(g.run_from, None);
    command(&mut g, Command::Undo);
    assert_eq!(belts(&g.sim), 0);
}

#[test]
fn a_drag_lays_it_too_but_a_slow_click_does_not() {
    let mut g = Game::new(Start::Sandbox(1));
    command(&mut g, Command::Hold(BELT));
    look_at(&mut g, (30, 30));
    let held = || Input { primary_held: true, ..Input::default() };
    frame(&mut g, Input { primary_pressed: true, ..held() });
    (0..10).for_each(|_| frame(&mut g, held()));
    frame(&mut g, Input::default());
    assert!(g.run_from.is_some() && belts(&g.sim) == 0, "still waiting for its end");
    command(&mut g, Command::Close);

    look_at(&mut g, (30, 30));
    frame(&mut g, Input { primary_pressed: true, ..held() });
    for _ in 0..10 {
        g.player.feet.x += 0.4 * CELL;
        frame(&mut g, held());
    }
    frame(&mut g, Input::default());
    frame(&mut g, Input::default());
    assert_eq!(belts(&g.sim), 5);
}

#[test]
fn clicking_one_cell_twice_lays_one_belt_the_way_the_tool_faces() {
    let mut g = Game::new(Start::Sandbox(1));
    command(&mut g, Command::Hold(BELT));
    command(&mut g, Command::Rotate);
    lay(&mut g, (30, 30), (30, 30));
    assert_eq!(belts(&g.sim), 1);
    assert_eq!(g.sim.entity_at(30, 30, Layer::Building).unwrap().dir(), S);
}

#[test]
fn right_click_calls_the_run_off_before_it_empties_the_hand() {
    let mut g = Game::new(Start::Sandbox(1));
    command(&mut g, Command::Hold(BELT));
    look_at(&mut g, (30, 30));
    click(&mut g);
    let right = || Input { secondary_pressed: true, ..Input::default() };
    frame(&mut g, right());
    assert_eq!((g.run_from, g.hand), (None, Some(BELT)));
    frame(&mut g, right());
    assert_eq!(g.hand, None);
    // so does taking something else in hand
    command(&mut g, Command::Hold(BELT));
    click(&mut g);
    assert!(g.run_from.is_some());
    command(&mut g, Command::Hold(POWER));
    assert_eq!(g.run_from, None);
    assert_eq!(belts(&g.sim), 0);
}

#[test]
fn the_whole_price_shows_and_is_paid_or_nothing_is_laid() {
    let mut g = Game::new(Start::Tutorial(1));
    let each = price_of(BELT, 0);
    g.sim.state_mut().company.cash = each * 4.0;
    command(&mut g, Command::Hold(BELT));
    look_at(&mut g, (30, 30));
    click(&mut g);
    look_at(&mut g, (34, 30));
    let h = hud(&mut g, false);
    assert!(h.target.starts_with("Can't lay this belt. Not enough cash"), "{}", h.target);
    assert_eq!(h.target_tone, Tone::Bad);
    click(&mut g);
    assert_eq!(belts(&g.sim), 0);
    look_at(&mut g, (33, 30));
    let total = autonation_sim::cash::money(each * 4.0);
    assert_eq!(hud(&mut g, false).target, format!("Lay 4 belts for {total}"));
    click(&mut g);
    assert_eq!((belts(&g.sim), g.sim.state().company.cash), (4, 0.0));
}

// ---- the way it finds ----

#[test]
fn from_a_building_to_a_building_it_joins_their_ports() {
    let mut g = Game::new(Start::Sandbox(1));
    put(&mut g.sim, MachineType::CoalMine, 30, 30, E);
    let gen_ = put(&mut g.sim, MachineType::Generator, 40, 34, E);
    let run = planned(&mut g.sim, BELT, (31, 30), (40, 35), E);
    assert_eq!((run.problem.clone(), run.from, run.into), (None, Some("Coal mine"), Some("Generator")));
    for (cell, dir) in run.pieces {
        put(&mut g.sim, BELT, cell.0, cell.1, dir);
    }
    (0..1200).for_each(|_| {
        g.sim.step();
    });
    assert!(g.sim.state().machine(gen_).unwrap().flow.as_ref().is_some_and(|f| f.inp.get("coal").is_some_and(|n| *n > 0)), "coal arrives");
}

#[test]
fn it_goes_round_what_stands_there_and_says_when_there_is_no_way() {
    let mut sim = sandbox();
    for y in 28..=32 {
        put(&mut sim, MachineType::Trash, 32, y, E);
    }
    let run = planned(&mut sim, BELT, (30, 30), (34, 30), E);
    assert_eq!(run.problem, None);
    assert_eq!(run.pieces.len(), 11, "three cells up or down and back");
    assert!(run.pieces.iter().all(|p| sim.entity_at(p.0.0, p.0.1, Layer::Building).is_none()));
    // walled in
    for (x, y) in [(39, 40), (41, 40), (40, 39), (40, 41)] {
        put(&mut sim, MachineType::Trash, x, y, E);
    }
    assert_eq!(planned(&mut sim, BELT, (40, 40), (45, 40), E).problem.as_deref(), Some("No free way through"));
}

#[test]
fn it_keeps_clear_of_what_other_belts_feed() {
    let mut sim = sandbox();
    put(&mut sim, BELT, 32, 29, S);
    let run = planned(&mut sim, BELT, (30, 30), (34, 30), E);
    assert_eq!(run.problem, None);
    assert!(!run.pieces.iter().any(|p| p.0 == (32, 30)), "{:?}", run.pieces);
}

#[test]
fn a_belt_can_be_continued_and_joined_from_the_side() {
    let mut g = Game::new(Start::Sandbox(1));
    for x in 30..33 {
        put(&mut g.sim, BELT, x, 30, E);
    }
    for x in 30..36 {
        put(&mut g.sim, BELT, x, 34, E);
    }
    // a belt that feeds the next one can't be branched off
    let why = planned(&mut g.sim, BELT, (31, 30), (31, 26), E).problem.unwrap();
    assert!(why.contains("splitter"), "{why}");
    command(&mut g, Command::Hold(BELT));
    look_at(&mut g, (32, 30));
    assert_eq!(hud(&mut g, false).target, "Continue this belt");
    click(&mut g);
    look_at(&mut g, (32, 34));
    assert!(hud(&mut g, false).target.ends_with("into the Belt"));
    click(&mut g);
    // the last belt turned south, and three more lead to the other line
    assert_eq!(g.sim.entity_at(32, 30, Layer::Building).unwrap().dir(), S);
    assert_eq!(belts(&g.sim), 12);
    assert_eq!(g.sim.entity_at(32, 33, Layer::Building).unwrap().dir(), S);
    command(&mut g, Command::Undo);
    assert_eq!(belts(&g.sim), 9);
    assert_eq!(g.sim.entity_at(32, 30, Layer::Building).unwrap().dir(), E, "the turn is undone with it");
}

#[test]
fn the_last_belt_turns_into_the_input_beside_it() {
    let mut sim = sandbox();
    // takes from the west
    put(&mut sim, MachineType::Splitter, 34, 30, E);
    let run = planned(&mut sim, BELT, (33, 34), (33, 30), N);
    assert_eq!((run.pieces.last().copied(), run.into), (Some(((33, 30), E)), Some("Splitter")));
}

#[test]
fn a_building_that_takes_or_gives_nothing_says_so() {
    let mut sim = sandbox();
    put(&mut sim, MachineType::Trash, 30, 30, E);
    put(&mut sim, MachineType::CoalMine, 34, 30, E);
    assert_eq!(planned(&mut sim, BELT, (30, 30), (30, 34), E).problem.as_deref(), Some("Nothing leaves the Trash by belt"));
    assert_eq!(planned(&mut sim, BELT, (30, 34), (34, 30), E).problem.as_deref(), Some("The Coal mine takes nothing by belt"));
}

#[test]
fn a_line_passes_under_buildings_and_reuses_what_is_there() {
    let mut sim = sandbox();
    put(&mut sim, MachineType::Trash, 32, 30, E);
    put(&mut sim, POWER, 33, 30, N);
    let run = planned(&mut sim, POWER, (30, 30), (35, 30), E);
    assert_eq!(run.problem, None);
    assert_eq!(run.pieces.iter().map(|p| p.0.0).collect::<Vec<_>>(), [30, 31, 32, 34, 35]);
    for ((x, y), _) in run.pieces {
        put(&mut sim, POWER, x, y, N);
    }
    assert_eq!(planned(&mut sim, POWER, (30, 30), (35, 30), E).problem.as_deref(), Some("Already connected"));
}

#[test]
fn a_line_from_a_generator_powers_a_server() {
    let mut sim = sandbox();
    put(&mut sim, MachineType::Generator, 30, 30, E);
    let server = put(&mut sim, MachineType::Server, 38, 36, E);
    let run = planned(&mut sim, POWER, (31, 31), (38, 36), E);
    assert_eq!((run.problem, run.from, run.into), (None, Some("Generator"), Some("Server")));
    for ((x, y), _) in run.pieces {
        put(&mut sim, POWER, x, y, N);
    }
    let v = autonation_sim::inspect::describe_machine(sim.world(), server).unwrap();
    assert!(v.power.unwrap().connected);
}

// ---- the filter splitter ----

#[test]
fn the_panel_picks_what_the_filter_splitter_sends_straight_on() {
    let mut g = Game::new(Start::Sandbox(1));
    let id = put(&mut g.sim, MachineType::FilterSplitter, 30, 30, E);
    g.panel = Some(Panel::Machine(id));
    let options = |g: &mut Game| hud(g, false).machine.unwrap().choice.unwrap().buttons;
    let all = options(&mut g);
    assert_eq!(all.len(), ItemKind::ALL.len());
    assert!(all.iter().all(|b| b.weight == Weight::Normal && b.icon.is_some()));
    assert!(items(&g.sim, 0.0).is_empty());
    command(&mut g, all[2].command.clone());
    frame(&mut g, Input::default());
    let kind = g.sim.state().machine(id).unwrap().filter.unwrap();
    assert_eq!(kind, ItemKind::ALL[2]);
    let picked = options(&mut g);
    assert_eq!(picked.iter().filter(|b| b.weight == Weight::Primary).count(), 1);
    // it stands on the roof
    let on_top = items(&g.sim, 0.0);
    assert!(on_top.len() == 1 && on_top[0].kind == kind && on_top[0].pos.y > 2.0);
    // the same button again: no filter
    command(&mut g, picked[2].command.clone());
    frame(&mut g, Input::default());
    assert_eq!(g.sim.state().machine(id).unwrap().filter, None);
    // other machines have nothing to choose
    let trash = put(&mut g.sim, MachineType::Trash, 34, 30, E);
    g.panel = Some(Panel::Machine(trash));
    assert!(hud(&mut g, false).machine.unwrap().choice.is_none());
}
