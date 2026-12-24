//! What each round adds: manager agents, swarms, the halls, the smart splitter's overflow, and the narrator's
//! remarks about rounds, products, areas and people leaving.

use autonation_sim::config::{
    AREAS, BUILDINGS, FAREWELLS, Level, LinkDef, MILESTONES, PRODUCTS, REMARKS, RemarkTrigger, TICKS_PER_MINUTE, UPGRADES, UpgradeEffect, building,
    connection, get_model,
};
use autonation_sim::entities::PLACEABLE;
use autonation_sim::inspect::{describe_machine, machine_io, machine_status};
use autonation_sim::staff::everybody;
use autonation_sim::tutorial::required_milestone;
use autonation_sim::{
    Action, ActionKind, CreateOptions, EntityType, ItemKind, Layer, LineType, MachineType, Sim, SimEvent,
};

const N: u8 = 0;
const E: u8 = 1;
const S: u8 = 2;

fn put(sim: &mut Sim, ty: MachineType, x: i32, y: i32, dir: u8) -> u32 {
    sim.queue(Action::place(ty, x, y, dir));
    sim.apply_pending();
    sim.entity_at(x, y, Layer::Building).expect("built").id()
}

fn belts(sim: &mut Sim, x: i32, y: i32, dir: u8, n: i32, tier: i64) {
    let (dx, dy) = [(0, -1), (1, 0), (0, 1), (-1, 0)][dir as usize];
    for i in 0..n {
        sim.queue(ActionKind::Place { ty: EntityType::Belt, x: x + dx * i, y: y + dy * i, dir: Some(dir), model: None, tier: Some(tier) });
    }
    sim.apply_pending();
}

/// Keep the belt at (x, y) loaded.
fn feed(sim: &mut Sim, x: i32, y: i32, kind: ItemKind) -> u64 {
    let id = sim.entity_at(x, y, Layer::Building).unwrap().id();
    if sim.state().belt(id).unwrap().item.is_some() {
        return 0;
    }
    let item = sim.world().new_item(kind);
    let b = sim.state_mut().belt_mut(id).unwrap();
    b.item = Some(item);
    b.progress = 0;
    1
}

fn taken(sim: &Sim, id: u32) -> u64 {
    sim.state().machine(id).unwrap().flow.as_ref().map_or(0, |f| f.inp.values().sum())
}

/// A sandbox with a power line and a compute line along row 12 from x = 3 on, and halls that never run dry.
fn powered() -> Sim {
    let mut sim = Sim::create(1, CreateOptions::default());
    let turbine = put(&mut sim, MachineType::TurbineHall, 0, 9, E);
    put(&mut sim, MachineType::GpuHall, 5, 9, E);
    sim.state_mut().machine_mut(turbine).unwrap().burn = 1e9;
    sim.queue(Action::place(LineType::PowerLine, 3, 11, E));
    for x in 3..45 {
        sim.queue(Action::place(LineType::PowerLine, x, 12, E));
        sim.queue(Action::place(LineType::ComputeLine, x, 12, E));
    }
    sim.apply_pending();
    sim
}

fn stock(sim: &mut Sim, id: u32, kind: ItemKind, n: usize) {
    for _ in 0..n {
        let item = sim.world().new_item(kind);
        sim.state_mut().machine_mut(id).unwrap().input.push(item);
    }
}

// ------------------------------------------------------------------ enough in every round

#[test]
fn every_round_offers_buildings_and_upgrades() {
    let round = |i: usize| if i == 0 { "Garage" } else { MILESTONES[i - 1].round };
    for i in 0..=MILESTONES.len() {
        let new: Vec<_> = PLACEABLE.iter().filter(|t| required_milestone(**t) == i as u32).collect();
        let recipes = PLACEABLE.iter().filter_map(|t| match t { EntityType::Machine(m) => Some(building(*m).recipes), _ => None });
        let recipes: Vec<_> = recipes.flat_map(|all| all.iter().skip(1)).filter(|r| r.work.requires_milestone.unwrap_or(0) == i as u32).map(|r| r.name).collect();
        let tiers = UPGRADES.iter().filter(|u| matches!(u.effect, UpgradeEffect::Tier { .. }) && u.requires_milestone == i as u32).count();
        assert!(new.len() + recipes.len() + tiers >= 3, "{}: {new:?}, {recipes:?} and {tiers} tiers", round(i));
        let upgrades = UPGRADES
            .iter()
            .filter(|u| u.requires_milestone == i as u32 && !matches!(u.effect, UpgradeEffect::Area { .. } | UpgradeEffect::Tier { .. }))
            .count()
            + tiers;
        assert!(upgrades >= 4, "{}: {upgrades} upgrades", round(i));
    }
}

#[test]
fn everything_can_be_picked_from_the_menu() {
    for (t, def) in MachineType::ALL.into_iter().zip(&BUILDINGS) {
        let exit = def.link.is_some_and(|l: LinkDef| !l.entrance);
        // what belongs in a shop is on the list of the shop (tests/jobs.rs)
        assert_eq!(PLACEABLE.contains(&t.into()), !exit && !def.small, "{t:?}");
    }
    assert!(connection(EntityType::Belt).is_some());
}

// ------------------------------------------------------------------ the manager agent

#[test]
fn a_manager_speeds_up_the_agents_around_it_and_only_them() {
    let mut sim = powered();
    let near = put(&mut sim, MachineType::Coder, 18, 13, E);
    let far = put(&mut sim, MachineType::Coder, 19, 13, E);
    let server = put(&mut sim, MachineType::DataMine, 11, 13, E);
    let boss = put(&mut sim, MachineType::Manager, 14, 10, E);
    let speeds = [near, far, server].map(|id| sim.world().speed_of(id));
    assert_eq!(speeds, [1.25, 1.0, 1.0]);
    let v = describe_machine(sim.world(), boss).unwrap();
    assert_eq!(v.manages.unwrap().agents, 1);
    assert_eq!(describe_machine(sim.world(), near).unwrap().managed, Some(0.25));
    assert!(machine_io(sim.world(), boss).unwrap().makes[0].text.contains("25% faster"));
    sim.step();
    assert_eq!(machine_status(sim.world(), boss).unwrap().state.key(), "working");

    // a second one adds nothing, and taking the first away leaves the second at it
    put(&mut sim, MachineType::Manager, 16, 10, E);
    assert_eq!(sim.world().speed_of(near), 1.25);
    sim.queue(ActionKind::Remove { x: 14, y: 10, layer: None });
    sim.apply_pending();
    assert_eq!(sim.world().speed_of(near), 1.25);
}

#[test]
fn a_manager_draws_compute_and_does_nothing_without_it() {
    let mut sim = powered();
    let coder = put(&mut sim, MachineType::Coder, 18, 13, E);
    let demand = |sim: &mut Sim| sim.world().networks(LineType::ComputeLine)[0].demand;
    let before = demand(&mut sim);
    put(&mut sim, MachineType::Manager, 14, 10, E);
    assert_eq!(demand(&mut sim), before + building(MachineType::Manager).compute.unwrap());
    // off the compute line
    sim.queue(ActionKind::Remove { x: 14, y: 10, layer: None });
    let boss = put(&mut sim, MachineType::Manager, 14, 14, E);
    assert_eq!(sim.world().speed_of(coder), 1.0);
    sim.step();
    assert_ne!(machine_status(sim.world(), boss).unwrap().state.key(), "working");
}

// ------------------------------------------------------------------ the bigger buildings

#[test]
fn a_swarm_writes_the_code_of_four_on_less_compute() {
    let mut sim = powered();
    let id = put(&mut sim, MachineType::Swarm, 20, 10, E);
    let model = get_model("1.0").coder;
    let v = describe_machine(sim.world(), id).unwrap();
    assert_eq!(v.compute.unwrap().demand, model.compute * 2.5);
    assert_eq!(v.buffer.unwrap().per_cycle, model.data_per_block * 4.0);
    stock(&mut sim, id, ItemKind::Data, 8);
    sim.run(model.cycle_ticks as u32 + 1);
    let m = sim.state().machine(id).unwrap();
    assert_eq!((m.output.len(), m.input.len()), (4, 0));
    assert!(m.output.iter().all(|i| i.kind == ItemKind::Code && i.model.as_deref() == Some("1.0")));
}

#[test]
fn the_halls_take_the_upgrades_of_what_they_replace() {
    let mut sim = powered();
    let supply = |sim: &mut Sim| (sim.world().networks(LineType::PowerLine)[0].supply, sim.world().networks(LineType::ComputeLine)[0].supply);
    let before = supply(&mut sim);
    assert_eq!(before, (48.0, 300.0));
    for u in ["turbo-generators", "gpu-cluster"] {
        sim.queue(ActionKind::Buy { upgrade: u.into() });
    }
    sim.state_mut().milestones_reached = vec![1, 2, 3, 4];
    sim.apply_pending();
    assert_eq!(supply(&mut sim), (72.0, 600.0));
}

#[test]
fn a_turbine_hall_burns_the_coal_of_two_mines() {
    let mut sim = Sim::create(1, CreateOptions::default());
    let hall = put(&mut sim, MachineType::TurbineHall, 10, 10, E);
    for y in [7, 13] {
        put(&mut sim, MachineType::CoalMine, 4, y, E);
    }
    belts(&mut sim, 6, 7, E, 3, 0);
    belts(&mut sim, 9, 7, S, 3, 0);
    belts(&mut sim, 9, 10, E, 1, 0);
    belts(&mut sim, 6, 13, E, 3, 0);
    belts(&mut sim, 9, 13, N, 2, 0);
    belts(&mut sim, 9, 11, E, 1, 0);
    sim.run(400);
    let mut lit = 0;
    for _ in 0..1000 {
        sim.step();
        // the last tick of a lump leaves nothing burning, and the next lump follows
        let m = sim.state().machine(hall).unwrap();
        lit += (m.burn > 0.0 || !m.input.is_empty()) as u32;
    }
    assert_eq!(lit, 1000);
}

// ------------------------------------------------------------------ the smart splitter's overflow

/// A smart splitter at (10, 10): straight on to a trash, or to a dead end when `shut`.
fn overflow(shut: bool, tier: i64) -> (Sim, [u32; 3]) {
    let mut sim = Sim::create(1, CreateOptions::default());
    belts(&mut sim, 7, 10, E, 3, tier);
    let id = put(&mut sim, MachineType::SmartSplitter, 10, 10, E);
    belts(&mut sim, 11, 10, E, 2, tier);
    belts(&mut sim, 10, 11, S, 1, tier);
    let side = put(&mut sim, MachineType::Trash, 10, 12, E);
    let front = if shut { 0 } else { put(&mut sim, MachineType::Trash, 13, 10, E) };
    (sim, [id, front, side])
}

#[test]
fn a_smart_splitter_leaks_nothing_while_the_belt_ahead_moves() {
    for tier in 0..3 {
        let (mut sim, [_, front, side]) = overflow(false, tier);
        for _ in 0..600 {
            feed(&mut sim, 7, 10, ItemKind::Code);
            sim.step();
        }
        assert!(taken(&sim, front) > 100, "tier {tier}");
        assert_eq!(taken(&sim, side), 0, "tier {tier}");
    }
}

#[test]
fn a_smart_splitter_sends_the_rest_aside_when_the_belt_ahead_is_full() {
    let (mut sim, [id, _, side]) = overflow(true, 0);
    let mut fed = 0;
    for _ in 0..800 {
        fed += feed(&mut sim, 7, 10, ItemKind::Code);
        sim.step();
    }
    let aside = taken(&sim, side);
    assert!(fed - aside <= 7, "{aside} of {fed} went aside");
    assert!(aside > 100, "at the full speed of the belt: {aside}");
    // with nowhere at all to go it says so
    sim.queue(ActionKind::Remove { x: 10, y: 11, layer: None });
    sim.queue(ActionKind::Remove { x: 11, y: 10, layer: None });
    for _ in 0..200 {
        feed(&mut sim, 7, 10, ItemKind::Code);
        sim.step();
    }
    let status = machine_status(sim.world(), id).unwrap();
    assert!(status.alert && status.message.contains("Nowhere to send"), "{status:?}");
}

// ------------------------------------------------------------------ the narrator

fn said(events: &[SimEvent], id: &str) -> bool {
    let text = REMARKS.iter().find(|r| r.id == id).unwrap_or_else(|| panic!("no remark {id}")).text;
    events.iter().any(|e| e.speaker.is_some() && e.text == text)
}

#[test]
fn there_is_a_remark_for_every_round_product_area_and_layoff() {
    let any = |f: &dyn Fn(&RemarkTrigger) -> bool| REMARKS.iter().any(|r| f(&r.trigger));
    for i in 0..=MILESTONES.len() {
        assert!(any(&|t| matches!(t, RemarkTrigger::Minutes { round, .. } if *round == i)), "round {i}");
    }
    assert!(MILESTONES.iter().all(|m| m.narration.is_some()));
    for p in PRODUCTS {
        assert!(any(&|t| matches!(t, RemarkTrigger::Product { product, .. } if *product == p.kind)), "{:?}", p.kind);
    }
    for a in AREAS.iter().filter(|a| a.for_sale) {
        assert!(any(&|t| matches!(t, RemarkTrigger::Area { area } if *area == a.id)), "{}", a.id);
    }
    assert!(any(&|t| matches!(t, RemarkTrigger::Layoffs { .. })));
    let mut ids: Vec<_> = REMARKS.iter().map(|r| r.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), REMARKS.len(), "ids are unique");
}

#[test]
fn remarks_come_once_when_their_moment_does() {
    let mut sim = Sim::create(1, CreateOptions { campaign: true, campus: true, tutorial: false });
    let minutes = sim.run(TICKS_PER_MINUTE * 16);
    assert!(said(&minutes, "round-garage"));
    assert!(!said(&sim.run(TICKS_PER_MINUTE), "round-garage"));
    sim.state_mut().milestones_reached = vec![1];
    sim.state_mut().company.cash = 1e9;
    sim.queue(ActionKind::Buy { upgrade: "office-hall".into() });
    sim.state_mut().stats.products.insert("aiFeature".into(), 1);
    let events = sim.run(2);
    assert!(said(&events, "area-office-hall") && said(&events, "product-ai-feature"));
    assert!(!said(&events, "area-annex") && !said(&events, "product-app"));
}

#[test]
fn every_farewell_is_different() {
    let mut sim = Sim::create(1, CreateOptions::default());
    let mut lines = vec![];
    for i in 0..FAREWELLS.len() as i32 {
        put(&mut sim, MachineType::Office, 2 + i * 2, 5, E);
        sim.queue(ActionKind::Hire { x: 2 + i * 2, y: 5, level: Level::Junior });
        sim.apply_pending();
        let worker = everybody(sim.state()).last().unwrap().0.id;
        sim.queue(ActionKind::LetGo { worker });
        lines.push(sim.apply_pending().pop().unwrap().text);
    }
    assert_eq!(sim.state().stats.laid_off, Some(FAREWELLS.len() as u64));
    assert!(lines.iter().all(|l| !l.contains("{name}")));
    let mut later: Vec<_> = lines.iter().map(|l| l.split(' ').skip(1).collect::<Vec<_>>().join(" ")).collect();
    later.sort_unstable();
    later.dedup();
    assert_eq!(later.len(), FAREWELLS.len());
    assert!(said(&sim.run(1), "layoffs-6"));
}
