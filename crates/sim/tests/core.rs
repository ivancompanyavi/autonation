//! The foundations every line stands on: belts, ports, networks, moves, undo, tiers, determinism, and the
//! model designer. The basic line of agents from the design doc is what most of them run on.

use autonation_sim::blueprint::{blueprint_effect, check_blueprint};
use autonation_sim::config::{BELT_TIERS, BLUEPRINT_TUNING, DEFAULT_BLUEPRINT, PieceType, PlacedPiece, PortKind, building};
use autonation_sim::entities::cycle_ticks;
use autonation_sim::inspect::{LiveState, StatusState, describe_ports, machine_status, model_designer};
use autonation_sim::ports::ports_of;
use autonation_sim::scenarios::{At, BASIC_LINE as L, BasicLineOptions, basic_line, big_factory};
use autonation_sim::{
    Action, ActionKind, CreateOptions, Entity, EntityType, EventLevel, Item, ItemKind, Layer, LineType, MachineEntity,
    MachineType, Sim, StallReason,
};

const E: u8 = 1;
const S: u8 = 2;
const W: u8 = 3;

fn sandbox() -> Sim {
    Sim::create(1, CreateOptions::default())
}

fn line(seed: u32) -> Sim {
    basic_line(&BasicLineOptions { seed: Some(seed), ..Default::default() })
}

fn at(sim: &mut Sim, p: At) -> MachineEntity {
    sim.entity_at(p.x, p.y, Layer::Building).and_then(|e| e.as_machine()).expect("a machine there").clone()
}

fn belt(x: i32, y: i32, dir: u8, tier: i64) -> Action {
    Action::new(ActionKind::Place { ty: EntityType::Belt, x, y, dir: Some(dir), model: None, tier: Some(tier) })
}

fn power(x: i32, y: i32) -> Action {
    Action::place(EntityType::Line(LineType::PowerLine), x, y, E)
}

fn load(sim: &mut Sim, x: i32, y: i32, id: u32, kind: ItemKind) {
    let belt = sim.entity_at(x, y, Layer::Building).expect("a belt").id();
    sim.state_mut().belt_mut(belt).unwrap().item = Some(Item::new(id, kind));
}

fn carried(sim: &mut Sim, x: i32, y: i32) -> Option<Item> {
    match sim.entity_at(x, y, Layer::Building) {
        Some(Entity::Belt(b)) => b.item.clone(),
        _ => None,
    }
}

fn warned(sim: &mut Sim) -> bool {
    sim.apply_pending().iter().any(|e| e.level == EventLevel::Warn)
}

/// What stands where, facing which way and running what.
fn layout(sim: &Sim) -> Vec<String> {
    let mut out: Vec<String> = sim
        .state()
        .entities
        .values()
        .map(|e| {
            let m = e.as_machine();
            format!("{:?}@{},{}:{:?}:{:?}", e.ty(), e.x(), e.y(), m.map(|m| m.dir), m.and_then(|m| m.model.clone()))
        })
        .collect();
    out.sort();
    out
}

fn all_of_it(dx: i32, dy: i32) -> ActionKind {
    ActionKind::Move { x0: 0, y0: 0, x1: 30, y1: 14, dx, dy, reconnect: None }
}

fn one(p: At, dx: i32, dy: i32) -> ActionKind {
    ActionKind::Move { x0: p.x, y0: p.y, x1: p.x, y1: p.y, dx, dy, reconnect: None }
}

#[test]
fn the_basic_line_ships_and_an_unreviewed_one_jams() {
    let mut sim = line(42);
    sim.run(4000);
    assert!(sim.state().stats.shipped >= 10, "{}", sim.state().stats.shipped);

    let mut sim = basic_line(&BasicLineOptions { seed: Some(42), reviewer: Some(false), ..Default::default() });
    let jammed = (0..4000).any(|_| {
        sim.step();
        at(&mut sim, L.assembler).jammed
    });
    assert!(jammed && carried(&mut sim, L.assembler_input.x, L.assembler_input.y).unwrap().defective);
    let shipped = sim.state().stats.shipped;
    sim.queue(ActionKind::ClearJam { x: L.assembler.x, y: L.assembler.y });
    sim.run(600);
    assert!(sim.state().stats.shipped > shipped, "clearing the jam lets it run again");
}

#[test]
fn a_reviewer_of_another_model_catches_the_fake_green_blocks() {
    let play = |reviewer: &str| {
        let mut sim = basic_line(&BasicLineOptions {
            seed: Some(42),
            coder_model: Some("2.0".into()),
            reviewer_model: Some(reviewer.into()),
            unlock: vec!["2.0".into()],
            ..Default::default()
        });
        let jam = (0..10_000).any(|_| {
            sim.step();
            at(&mut sim, L.assembler).jammed
        });
        let stuck = carried(&mut sim, L.assembler_input.x, L.assembler_input.y);
        (jam, stuck, sim)
    };
    let (jam, stuck, _) = play("2.0");
    assert!(jam && stuck.is_some_and(|i| i.fake_green && i.validated), "the same model waves its own tricks through");
    let (jam, _, sim) = play("1.0");
    assert!(!jam && sim.state().stats.fake_green_produced > 0 && sim.state().stats.shipped > 0);
}

#[test]
fn a_training_run_slows_every_agent_on_its_network() {
    let mut sim = line(42);
    sim.queue(ActionKind::Pitch);
    sim.queue(ActionKind::Pitch);
    sim.run(2000);
    let (coder, reviewer) = (at(&mut sim, L.coder).id, at(&mut sim, L.reviewer).id);
    assert_eq!(sim.machine_speed(coder), 1.0);
    sim.queue(ActionKind::StartTraining { research: "train-2.0".into(), x: L.compute_cell.x, y: L.compute_cell.y });
    sim.run(10);
    let net = sim.network_of(coder, LineType::ComputeLine).unwrap();
    assert_eq!(net.demand, 50.0, "coder, reviewer and the run");
    assert_eq!(net.ratio, building(MachineType::Server).supplies.unwrap().amount / 50.0);
    assert_eq!(sim.machine_speed(coder), net.ratio);
    assert_eq!(sim.machine_speed(reviewer), net.ratio);
    for _ in 0..6000 {
        sim.step();
        if sim.state().training.is_none() {
            break;
        }
    }
    sim.step();
    assert!(sim.state().unlocked_models.iter().any(|m| m == "2.0"));
    assert_eq!(sim.machine_speed(coder), 1.0);
}

#[test]
fn half_the_power_is_half_the_speed_but_not_for_the_coal_mine() {
    let build = |generators: i32| {
        let mut sim = sandbox();
        for g in 0..generators {
            let y = 2 + g * 4;
            sim.queue(Action::place(MachineType::CoalMine, 0, y, E));
            sim.queue(belt(2, y, E, 0));
            sim.queue(Action::place(MachineType::Generator, 3, y, E));
            sim.queue(belt(2, y + 1, S, 0));
            sim.queue(belt(2, y + 2, S, 0));
            sim.queue(Action::place(MachineType::Trash, 2, y + 3, S));
        }
        for y in 0..20 {
            sim.queue(power(5, y));
        }
        for i in 0..4 {
            sim.queue(Action::place(MachineType::Server, 6, i * 3, S));
        }
        sim.queue(Action::place(MachineType::DataMine, 6, 13, E));
        sim.queue(power(6, 12));
        sim.queue(belt(8, 13, E, 0));
        sim.queue(Action::place(MachineType::Trash, 9, 13, E));
        sim.run(200);
        let made = |s: &Sim, k| s.state().stats.produced_of(k) as f64;
        let (d, c) = (made(&sim, ItemKind::Data), made(&sim, ItemKind::Coal));
        sim.run(4000);
        (made(&sim, ItemKind::Data) - d, (made(&sim, ItemKind::Coal) - c) / generators as f64)
    };
    let (full, half) = (build(2), build(1));
    assert!((1.9..2.1).contains(&(full.0 / half.0)), "{full:?} {half:?}");
    assert_eq!(full.1, half.1);
}

#[test]
fn the_same_seed_and_actions_give_the_same_game_and_so_does_a_save() {
    let (mut a, mut b) = (line(99), line(99));
    for t in 0..3000 {
        if t == 2500 {
            for s in [&mut a, &mut b] {
                s.queue(ActionKind::ClearJam { x: L.assembler.x, y: L.assembler.y });
            }
        }
        a.step();
        b.step();
    }
    assert_eq!(a.serialize(), b.serialize());
    let mut c = Sim::deserialize(&a.serialize()).unwrap();
    a.run(3000);
    c.run(3000);
    assert_eq!(a.serialize(), c.serialize());
}

#[test]
fn a_factory_of_two_hundred_buildings_keeps_shipping() {
    let mut sim = big_factory(3, 5);
    assert!(sim.state().entities.len() >= 200);
    sim.run(10_000);
    assert!(sim.state().stats.shipped > 0);
}

#[test]
fn belts_carry_what_their_tier_says_and_never_head_on() {
    for (tier, def) in BELT_TIERS.iter().enumerate() {
        let mut sim = sandbox();
        for x in 0..60 {
            sim.queue(belt(x, 0, E, tier as i64));
        }
        sim.queue(Action::place(MachineType::Trash, 60, 0, E));
        sim.apply_pending();
        for x in 0..60 {
            load(&mut sim, x, 0, 1000 + x as u32, ItemKind::Coal);
        }
        sim.run(40); // two seconds
        assert_eq!(sim.state().stats.trashed, (2.0 * def.capacity) as u64, "{}", def.name);
    }
    let mut sim = sandbox();
    sim.queue(belt(0, 0, E, 0));
    sim.queue(belt(1, 0, W, 0));
    sim.apply_pending();
    load(&mut sim, 0, 0, 1, ItemKind::Coal);
    sim.run(20);
    assert_eq!(carried(&mut sim, 0, 0).unwrap().id, 1);
}

#[test]
fn ports_turn_with_the_building_and_are_the_only_way_in_and_out() {
    let find = |dir, kind| {
        let p = ports_of(MachineType::Generator, 10, 10, dir).into_iter().find(|p| p.kind == kind).unwrap();
        (p.x, p.y, p.side, p.ox, p.oy)
    };
    assert_eq!(find(E, PortKind::Power), (11, 11, 1, 12, 11));
    assert_eq!(find(S, PortKind::Power), (10, 11, 2, 10, 12));

    // coal gets in at the generator's port, one cell further down it doesn't
    for (y, gets_in) in [(0, true), (1, false)] {
        let mut sim = sandbox();
        sim.queue(Action::place(MachineType::Generator, 1, 0, E));
        sim.queue(belt(0, y, E, 0));
        sim.apply_pending();
        load(&mut sim, 0, y, 1, ItemKind::Coal);
        sim.run(20);
        assert_eq!(carried(&mut sim, 0, y).is_none(), gets_in);
    }

    // a line joins a machine only at a port of its kind
    for (x, y, joined) in [(5, 4, true), (6, 4, false), (4, 5, false)] {
        let mut sim = sandbox();
        sim.queue(Action::place(MachineType::DataMine, 5, 5, E));
        sim.queue(power(x, y));
        sim.apply_pending();
        let id = at(&mut sim, At { x: 5, y: 5 }).id;
        assert_eq!(sim.network_of(id, LineType::PowerLine).is_some(), joined, "{x},{y}");
    }

    let mut sim = line(1);
    let coder = at(&mut sim, L.coder);
    assert!(describe_ports(sim.world(), &coder).iter().all(|p| p.connected));
    sim.queue(ActionKind::Remove { x: L.coder.x + 1, y: L.coder.y, layer: None });
    sim.apply_pending();
    let out = describe_ports(sim.world(), &coder).into_iter().find(|p| p.port.kind == PortKind::Out).unwrap();
    assert!(!out.connected);
}

#[test]
fn a_line_moved_whole_works_exactly_as_before() {
    let (mut moved, mut still) = (line(42), line(42));
    moved.run(1000);
    still.run(1000);
    moved.queue(all_of_it(30, 40));
    moved.run(3000);
    still.run(3000);
    assert_eq!(moved.state().stats, still.state().stats);
    assert!(moved.entity_at(L.assembler.x, L.assembler.y, Layer::Building).is_none());
}

#[test]
fn a_move_onto_something_or_off_the_map_changes_nothing() {
    let mut sim = line(42);
    let before = sim.serialize();
    sim.queue(one(L.coder, 2, 0));
    assert!(warned(&mut sim));
    sim.queue(all_of_it(0, -5));
    assert!(warned(&mut sim));
    assert_eq!(sim.serialize(), before);
    sim.queue(all_of_it(1, 0)); // over its own old place is fine
    assert!(!warned(&mut sim));
}

#[test]
fn a_moved_building_is_joined_up_again() {
    for (what, dx, dy) in [(L.server, 0, -3), (L.assembler, 1, 4), (L.coder, 0, 3)] {
        let mut sim = line(42);
        sim.queue(one(what, dx, dy));
        assert!(!warned(&mut sim), "{what:?}");
        assert_eq!(sim.networks(LineType::PowerLine).len(), 1);
        sim.run(4000);
        assert!(sim.state().stats.shipped >= 10, "{what:?}");
    }
    // walled in, it moves all the same and says so
    let mut sim = line(42);
    for (x, y) in [(39, 40), (41, 40), (40, 39), (40, 41)] {
        sim.queue(Action::place(MachineType::Trash, x, y, E));
    }
    sim.apply_pending();
    sim.queue(one(L.coder, 40 - L.coder.x, 40 - L.coder.y));
    assert!(warned(&mut sim));
    assert_eq!(at(&mut sim, At { x: 40, y: 40 }).ty, MachineType::Coder);
}

#[test]
fn undo_takes_back_a_drag_at_once_and_every_kind_of_change() {
    let mut sim = sandbox();
    sim.queue(Action::place(MachineType::Trash, 9, 0, E));
    sim.apply_pending();
    let before = layout(&sim);
    for x in 0..5 {
        sim.queue(Action { group: Some(7.0), ..belt(x, 0, E, 0) });
    }
    sim.queue(ActionKind::Undo);
    sim.apply_pending();
    assert_eq!(layout(&sim), before);

    let mut sim = basic_line(&BasicLineOptions { unlock: vec!["2.0".into()], ..Default::default() });
    let original = layout(&sim);
    sim.run(200);
    sim.queue(ActionKind::Remove { x: L.trash.x, y: L.trash.y, layer: None });
    sim.queue(ActionKind::Rotate { x: L.coder.x, y: L.coder.y });
    sim.queue(ActionKind::Upgrade { x: L.reviewer.x, y: L.reviewer.y });
    sim.queue(one(L.server, 0, -2));
    sim.apply_pending();
    assert_ne!(layout(&sim), original);
    for _ in 0..4 {
        sim.queue(ActionKind::Undo);
    }
    sim.apply_pending();
    assert_eq!(layout(&sim), original);
    let shipped = sim.state().stats.shipped;
    sim.run(2000);
    assert!(sim.state().stats.shipped > shipped);
}

#[test]
fn a_machine_says_why_it_stands_still() {
    let status = |sim: &mut Sim, p: At| {
        let id = at(sim, p).id;
        machine_status(sim.world(), id).unwrap()
    };
    let mut sim = line(42);
    sim.run(1600);
    let machines: Vec<u32> = sim.state().entities.values().filter_map(|e| e.as_machine()).map(|m| m.id).collect();
    for id in machines {
        let s = machine_status(sim.world(), id).unwrap();
        assert!(!s.alert, "{}", s.message);
    }
    sim.queue(ActionKind::Remove { x: L.generator_b.x, y: L.generator_b.y, layer: None });
    sim.queue(Action::place(MachineType::DataMine, 5, 9, E));
    sim.run(200);
    assert_eq!(status(&mut sim, L.coder).state, StatusState::Live(LiveState::Slow));

    let mut sim = sandbox();
    let here = At { x: 5, y: 5 };
    sim.queue(Action::place_model(MachineType::Coder, 5, 5, E, "1.0"));
    sim.queue(Action::place(MachineType::CoalMine, 0, 0, E));
    sim.queue(Action::place(MachineType::Generator, 10, 0, E));
    sim.run(25);
    assert_eq!(status(&mut sim, here).state, StatusState::Stall(StallReason::NoPower));
    let mine = status(&mut sim, At { x: 0, y: 0 });
    assert!(mine.state == StatusState::Stall(StallReason::Blocked) && !mine.alert, "no alarm at once");
    sim.run(300);
    assert!(status(&mut sim, At { x: 0, y: 0 }).alert);
    assert_eq!(status(&mut sim, At { x: 10, y: 0 }).state, StatusState::Stall(StallReason::Starved));
}

fn piece(piece: PieceType, x: i32, y: i32) -> PlacedPiece {
    PlacedPiece { piece, x, y }
}

#[test]
fn a_blueprint_needs_its_pieces_cabled_in_order() {
    let ok = check_blueprint(DEFAULT_BLUEPRINT);
    assert!(ok.valid);
    assert_eq!(blueprint_effect(DEFAULT_BLUEPRINT).cycle, 1.0);
    assert!(!check_blueprint(&[]).valid);
    let gap: Vec<_> = DEFAULT_BLUEPRINT.iter().copied().filter(|p| (p.x, p.y) != (3, 2)).collect();
    assert!(!check_blueprint(&gap).valid);
    let touching = [
        piece(PieceType::Tokenizer, 0, 0),
        piece(PieceType::Prefill, 1, 0),
        piece(PieceType::Decode, 2, 0),
        piece(PieceType::Sampler, 3, 0),
    ];
    assert!(!check_blueprint(&touching).valid, "touching is not cabled");
    let mut cached = DEFAULT_BLUEPRINT.to_vec();
    cached.push(piece(PieceType::KvCache, 4, 0));
    cached.push(piece(PieceType::Cable, 4, 1));
    let e = blueprint_effect(&cached);
    let t = BLUEPRINT_TUNING;
    assert!((e.cycle - (t.prefill_share + t.decode_share * t.kv_cache_decode)).abs() < 1e-9);
    assert_eq!(e.power, t.kv_cache_power);
}

#[test]
fn agents_run_a_new_blueprint_once_it_is_applied() {
    let mut sim = basic_line(&BasicLineOptions { unlock: vec!["2.0".into()], ..Default::default() });
    let add = |sim: &mut Sim| {
        for (p, y) in [(PieceType::KvCache, 0), (PieceType::Cable, 1)] {
            sim.queue(ActionKind::BlueprintPlace { model: "1.0".into(), piece: p, x: 4, y });
        }
    };
    add(&mut sim);
    assert!(warned(&mut sim), "closed before Series A");
    sim.state_mut().milestones_reached = vec![1, 2];
    let coder = at(&mut sim, L.coder);
    let ticks = |sim: &Sim| cycle_ticks(&coder, Some(&sim.state().blueprints));
    let before = ticks(&sim);
    add(&mut sim);
    sim.apply_pending();
    assert_eq!(ticks(&sim), before);
    assert!(model_designer(sim.world(), "1.0").changed);
    sim.queue(ActionKind::BlueprintApply { model: "1.0".into() });
    sim.apply_pending();
    assert!(ticks(&sim) < before);
    // a broken draft can't be applied, and discarding it brings back what runs
    sim.queue(ActionKind::BlueprintRemove { model: "1.0".into(), x: 6, y: 2 });
    sim.queue(ActionKind::BlueprintApply { model: "1.0".into() });
    assert!(warned(&mut sim));
    sim.queue(ActionKind::BlueprintDiscard { model: "1.0".into() });
    sim.apply_pending();
    assert!(!model_designer(sim.world(), "1.0").changed);
}
