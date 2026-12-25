//! Splitters, mergers and filter splitters: fair turns, full belts skipped, nothing lost, and fast
//! enough for the fastest belt.

use autonation_sim::config::{BELT_TIERS, MILESTONES, TICKS_PER_SECOND, building};
use autonation_sim::entities::has_filter;
use autonation_sim::inspect::{
    StatusState, dismantle_view, filter_view, machine_io, machine_status, run_view, unlock_hint,
};
use autonation_sim::sprints::finish_sprints;
use autonation_sim::{
    Action, ActionKind, CreateOptions, Entity, EntityType, Item, ItemKind, Layer, MachineType, Sim,
    StallReason,
};

const N: u8 = 0;
const E: u8 = 1;
const S: u8 = 2;

fn sandbox() -> Sim {
    Sim::create(1, CreateOptions::default())
}

fn put(sim: &mut Sim, ty: MachineType, x: i32, y: i32, dir: u8) -> u32 {
    sim.queue(Action::place(ty, x, y, dir));
    sim.apply_pending();
    id_at(sim, x, y)
}

fn id_at(sim: &mut Sim, x: i32, y: i32) -> u32 {
    sim.entity_at(x, y, Layer::Building).expect("built").id()
}

/// Belts of `tier` from (x, y) on, `n` cells towards `dir`.
fn belts(sim: &mut Sim, x: i32, y: i32, dir: u8, n: i32, tier: i64) {
    let (dx, dy) = [(0, -1), (1, 0), (0, 1), (-1, 0)][dir as usize];
    for i in 0..n {
        sim.queue(ActionKind::Place {
            ty: EntityType::Belt,
            x: x + dx * i,
            y: y + dy * i,
            dir: Some(dir),
            model: None,
            tier: Some(tier),
        });
    }
    sim.apply_pending();
}

/// Keep the belt at (x, y) loaded with items of `kind`; returns how many went on.
fn feed(sim: &mut Sim, x: i32, y: i32, kind: ItemKind) -> usize {
    let id = id_at(sim, x, y);
    let next = sim.state().next_id;
    let b = sim.state_mut().belt_mut(id).unwrap();
    if b.item.is_some() {
        return 0;
    }
    b.item = Some(Item::new(next, kind));
    b.progress = 0;
    sim.state_mut().next_id += 1;
    1
}

fn trashed_at(sim: &Sim, id: u32, kind: ItemKind) -> u64 {
    let m = sim.state().machine(id).unwrap();
    let taken = m.flow.as_ref().and_then(|f| f.inp.get(kind.key()));
    taken.copied().unwrap_or(0)
}

/// A splitter at (10, 10) fed from the west, with a belt into a trash on each of its other sides.
fn splitter(sim: &mut Sim, ty: MachineType, tier: i64) -> (u32, [u32; 3]) {
    belts(sim, 7, 10, E, 3, tier);
    let id = put(sim, ty, 10, 10, E);
    belts(sim, 10, 9, N, 2, tier);
    belts(sim, 11, 10, E, 2, tier);
    belts(sim, 10, 11, S, 2, tier);
    let trash = [(10, 7), (13, 10), (10, 13)].map(|(x, y)| put(sim, MachineType::Trash, x, y, E));
    (id, trash)
}

#[test]
fn a_splitter_shares_evenly_at_the_speed_of_any_belt() {
    for (tier, def) in BELT_TIERS.iter().enumerate() {
        let mut sim = sandbox();
        let (_, trash) = splitter(&mut sim, MachineType::Splitter, tier as i64);
        let seconds = 60;
        for _ in 0..seconds * TICKS_PER_SECOND {
            feed(&mut sim, 7, 10, ItemKind::Code);
            sim.step();
        }
        let got = trash.map(|t| trashed_at(&sim, t, ItemKind::Code));
        let (lo, hi) = (got.iter().min().unwrap(), got.iter().max().unwrap());
        assert!(hi - lo <= 1, "{}: {got:?}", def.name);
        let all: u64 = got.iter().sum();
        // feeding by hand between ticks costs the first belt a tick per item at most
        let ticks = def.ticks_per_cell.unwrap() as f64;
        let floor = def.capacity * seconds as f64 * ticks / (ticks + 1.0) - 10.0;
        assert!(all as f64 >= floor, "{}: {all} of {floor}", def.name);
    }
}

#[test]
fn a_splitter_skips_a_full_belt_and_a_side_with_no_belt() {
    let mut sim = sandbox();
    let (id, trash) = splitter(&mut sim, MachineType::Splitter, 0);
    // the front belt ends nowhere now, and the north side has no belt at all
    for (x, y) in [(13, 10), (10, 9)] {
        sim.queue(ActionKind::Remove { x, y, layer: None });
    }
    sim.apply_pending();
    for _ in 0..1200 {
        feed(&mut sim, 7, 10, ItemKind::Code);
        sim.step();
    }
    assert_eq!(trashed_at(&sim, trash[0], ItemKind::Code), 0);
    assert!(trashed_at(&sim, trash[2], ItemKind::Code) > 200, "all of it goes south");
    assert!(!machine_status(sim.world(), id).unwrap().alert);
}

#[test]
fn a_splitter_with_every_way_blocked_waits_and_loses_nothing() {
    let mut sim = sandbox();
    let (id, trash) = splitter(&mut sim, MachineType::Splitter, 0);
    for (x, y) in [(10, 7), (13, 10), (10, 13)] {
        sim.queue(ActionKind::Remove { x, y, layer: None });
    }
    sim.apply_pending();
    let mut fed = 0;
    for _ in 0..600 {
        fed += feed(&mut sim, 7, 10, ItemKind::Code);
        sim.step();
    }
    let held = |sim: &Sim| -> usize {
        let on = |e: &Entity| match e {
            Entity::Belt(b) => b.item.is_some() as usize,
            Entity::Machine(m) => m.output.len(),
            Entity::Line(_) => 0,
        };
        sim.state().entities.values().map(on).sum()
    };
    assert_eq!(held(&sim), fed);
    assert_eq!(fed, 3 + 1 + 6, "every belt full, and one item inside");
    // waiting behind full belts is normal: no alarm, but it says so
    let status = machine_status(sim.world(), id).unwrap();
    assert_eq!(status.state, StatusState::Stall(StallReason::Blocked));
    assert!(status.message.contains("full") && !status.alert, "{status:?}");
    assert_eq!(dismantle_view(sim.world(), id).unwrap().items_lost, 1);
    // with no belt to put it on at all, it calls the player
    for (x, y) in [(10, 9), (11, 10), (10, 11)] {
        sim.queue(ActionKind::Remove { x, y, layer: None });
    }
    sim.run(200);
    let status = machine_status(sim.world(), id).unwrap();
    assert!(status.message.contains("run a belt") && status.alert, "{status:?}");
    assert!(sim.entity(trash[0]).is_none());
}

/// A merger at (10, 10) fed from the north, west and south, into a trash to the east.
fn merger(sim: &mut Sim, out_tier: i64) -> (u32, u32) {
    // laid in an order that gives the southern belt the lowest id
    belts(sim, 10, 12, N, 2, 0);
    belts(sim, 8, 10, E, 2, 0);
    belts(sim, 10, 8, S, 2, 0);
    let id = put(sim, MachineType::Merger, 10, 10, E);
    belts(sim, 11, 10, E, 2, out_tier);
    let trash = put(sim, MachineType::Trash, 13, 10, E);
    (id, trash)
}

#[test]
fn a_merger_takes_from_each_belt_in_turn() {
    let sources = [(10, 8, ItemKind::Code), (8, 10, ItemKind::Story), (10, 12, ItemKind::Coal)];
    for out_tier in 0..BELT_TIERS.len() as i64 {
        let mut sim = sandbox();
        let (_, trash) = merger(&mut sim, out_tier);
        for _ in 0..2400 {
            for (x, y, kind) in sources {
                feed(&mut sim, x, y, kind);
            }
            sim.step();
        }
        let got = sources.map(|(_, _, k)| trashed_at(&sim, trash, k));
        let (lo, hi) = (got.iter().min().unwrap(), got.iter().max().unwrap());
        assert!(hi - lo <= 1, "tier {out_tier}: {got:?}");
        assert!(*lo > 150, "tier {out_tier}: {got:?}");
    }
}

#[test]
fn an_empty_belt_does_not_hold_up_a_merger() {
    let mut sim = sandbox();
    let (_, trash) = merger(&mut sim, 0);
    for _ in 0..1200 {
        feed(&mut sim, 10, 12, ItemKind::Coal);
        sim.step();
    }
    assert!(trashed_at(&sim, trash, ItemKind::Coal) > 220);
}

fn choose(sim: &mut Sim, item: Option<ItemKind>) {
    sim.queue(ActionKind::SetFilter { x: 10, y: 10, item });
    sim.apply_pending();
}

#[test]
fn a_smart_splitter_sends_the_chosen_kind_up_and_the_rest_straight_on() {
    let mut sim = sandbox();
    let (id, [north, front, south]) = splitter(&mut sim, MachineType::SmartSplitter, 0);
    let kinds = [ItemKind::Code, ItemKind::Story];
    let mut next = 0;
    let mut run = |sim: &mut Sim, ticks: u32| {
        for _ in 0..ticks {
            next += feed(sim, 7, 10, kinds[next % 2]);
            sim.step();
        }
    };
    // with nothing chosen, nothing takes the filter port
    run(&mut sim, 400);
    assert_eq!(trashed_at(&sim, north, ItemKind::Code) + trashed_at(&sim, north, ItemKind::Story), 0);
    assert!(trashed_at(&sim, front, ItemKind::Code) > 30);
    assert!(machine_status(sim.world(), id).unwrap().message.contains("No item chosen"));
    let before = trashed_at(&sim, front, ItemKind::Code);
    choose(&mut sim, Some(ItemKind::Code));
    run(&mut sim, 400);
    assert!(trashed_at(&sim, north, ItemKind::Code) > 30);
    assert_eq!(trashed_at(&sim, north, ItemKind::Story), 0);
    let on_the_way = trashed_at(&sim, front, ItemKind::Code) - before;
    assert!(on_the_way <= 5, "only what had already left: {on_the_way}");
    assert!(trashed_at(&sim, front, ItemKind::Story) > 40);
    let aside: u64 = kinds.iter().map(|&k| trashed_at(&sim, south, k)).sum();
    assert_eq!(aside, 0, "the belt ahead always had room");
}

#[test]
fn a_chosen_kind_with_no_way_out_waits_rather_than_overflow() {
    let mut sim = sandbox();
    let (id, [_, front, south]) = splitter(&mut sim, MachineType::SmartSplitter, 0);
    choose(&mut sim, Some(ItemKind::Code));
    sim.queue(ActionKind::Remove { x: 10, y: 9, layer: None });
    for _ in 0..400 {
        feed(&mut sim, 7, 10, ItemKind::Code);
        sim.step();
    }
    assert_eq!(trashed_at(&sim, front, ItemKind::Code) + trashed_at(&sim, south, ItemKind::Code), 0);
    let status = machine_status(sim.world(), id).unwrap();
    assert!(status.alert && status.message.contains("filter port"), "{status:?}");
}

#[test]
fn choosing_an_item_is_saved_shown_and_undone() {
    let mut sim = sandbox();
    let id = put(&mut sim, MachineType::SmartSplitter, 10, 10, E);
    choose(&mut sim, Some(ItemKind::Data));
    let chosen = |sim: &mut Sim| {
        let options = filter_view(sim.world(), id).unwrap();
        assert_eq!(options.len(), ItemKind::ALL.len());
        options.into_iter().find(|o| o.chosen).map(|o| o.kind)
    };
    assert_eq!(chosen(&mut sim), Some(ItemKind::Data));
    assert!(machine_io(sim.world(), id).unwrap().makes[0].text.starts_with("Data"));
    let mut loaded = Sim::deserialize(&sim.serialize()).unwrap();
    assert_eq!(chosen(&mut loaded), Some(ItemKind::Data));
    choose(&mut sim, None);
    assert_eq!(chosen(&mut sim), None);
    sim.queue(ActionKind::Undo);
    sim.apply_pending();
    assert_eq!(chosen(&mut sim), Some(ItemKind::Data));
    // nothing else has a filter
    let plain = put(&mut sim, MachineType::Splitter, 20, 20, E);
    sim.queue(ActionKind::SetFilter { x: 20, y: 20, item: Some(ItemKind::Data) });
    assert_eq!(sim.apply_pending().len(), 1, "it says why not");
    assert!(filter_view(sim.world(), plain).is_none());
}

#[test]
fn they_open_with_the_rounds_that_say_so() {
    let mut sim = Sim::create(1, CreateOptions { tutorial: false, campaign: true, campus: false });
    for ty in [MachineType::Splitter, MachineType::Merger, MachineType::SmartSplitter] {
        let round = building(ty).requires_milestone.unwrap();
        assert_eq!(round, if has_filter(ty) { 2 } else { 1 });
        assert!(unlock_hint(sim.world(), ty.into()).is_some());
        let m = &MILESTONES[round as usize - 1];
        // a sprint opens the smart one, and says so
        assert!(has_filter(ty) || m.unlocks.iter().any(|u| u.to_lowercase().contains(&building(ty).name.to_lowercase())), "{ty:?}");
    }
    sim.state_mut().milestones_reached = vec![1, 2];
    finish_sprints(sim.state_mut());
    for ty in [MachineType::Splitter, MachineType::Merger, MachineType::SmartSplitter] {
        assert_eq!(unlock_hint(sim.world(), ty.into()), None);
    }
}

#[test]
fn the_price_of_a_run_is_what_laying_it_takes() {
    let mut sim = Sim::create(1, CreateOptions { tutorial: false, campaign: true, campus: false });
    let cash = sim.state().company.cash;
    let v = run_view(sim.world(), EntityType::Belt, 6, 0, (0, 0));
    assert!(v.problems.is_empty());
    belts(&mut sim, 5, 5, E, 6, 0);
    assert_eq!(cash - sim.state().company.cash, v.price.unwrap());
    let many = run_view(sim.world(), EntityType::Belt, 100_000, 0, (0, 0));
    assert!(many.problems[0].contains("Not enough cash"));
    assert_eq!(run_view(sandbox().world(), EntityType::Belt, 100_000, 0, (0, 0)).price, None);
}

#[test]
fn the_sample_line_merges_picks_and_deals_without_a_jam() {
    let mut sim = autonation_sim::scenarios::junction_line(1);
    for _ in 0..6000 {
        sim.step();
    }
    let got = |sim: &mut Sim, x, y| -> Vec<String> {
        let id = id_at(sim, x, y);
        let flow = sim.state().machine(id).unwrap().flow.clone().unwrap();
        flow.inp.keys().cloned().collect()
    };
    assert_eq!(got(&mut sim, 10, 5), ["coal"], "only coal goes up");
    for (x, y) in [(13, 5), (15, 7), (13, 9)] {
        let kinds = got(&mut sim, x, y);
        assert!(!kinds.is_empty() && !kinds.contains(&"coal".to_string()), "({x}, {y}) got {kinds:?}");
    }
}
