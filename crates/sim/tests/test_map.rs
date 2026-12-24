//! The test map has everything there is, at work. When one of these fails for a new building or recipe, look at how
//! `test_map.rs` makes a stand: the campus may be full, or the building needs something that a stand doesn't give it.

use std::collections::BTreeSet;

use autonation_sim::config::{AgentRole, MODELS, PRODUCTS, Quirk, building};
use autonation_sim::entities::{PLACEABLE, needs_compute, needs_power, work};
use autonation_sim::inspect::machine_status;
use autonation_sim::test_map::{NEWEST, test_map, test_map_with_warnings};
use autonation_sim::{Entity, EntityType, LineType, MachineEntity, MachineType, Sim};

fn machines(sim: &Sim) -> impl Iterator<Item = &MachineEntity> {
    sim.state().entities.values().filter_map(Entity::as_machine)
}

#[test]
fn it_can_be_built() {
    assert_eq!(test_map_with_warnings(1).1, Vec::<String>::new());
}

#[test]
fn everything_there_is_stands_on_it() {
    let sim = test_map(1);
    let mut missing = vec![];
    for ty in MachineType::ALL {
        if !machines(&sim).any(|m| m.ty == ty) {
            missing.push(building(ty).name.to_string());
        }
        for (i, r) in building(ty).recipes.iter().enumerate() {
            let set = |m: &MachineEntity| m.recipe.as_deref().map_or(i == 0, |id| id == r.id);
            if !machines(&sim).any(|m| m.ty == ty && set(m)) {
                missing.push(format!("{}: {}", building(ty).name, r.name));
            }
        }
    }
    for ty in PLACEABLE.iter().filter(|t| t.machine().is_none()) {
        for tier in 0..3 {
            let there = |e: &Entity| match e {
                Entity::Belt(b) => *ty == EntityType::Belt && b.tier == tier,
                Entity::Line(l) => *ty == l.ty.into() && l.tier == tier,
                _ => false,
            };
            if !sim.state().entities.values().any(there) {
                missing.push(format!("{ty:?}, tier {tier}"));
            }
        }
    }
    assert!(missing.is_empty(), "not on the test map: {missing:#?}");
}

#[test]
fn every_quirk_has_a_coder() {
    let sim = test_map(1);
    let shown: BTreeSet<&str> = machines(&sim).filter(|m| building(m.ty).agent == Some(AgentRole::Coder)).filter_map(|m| m.model.as_deref()).collect();
    for quirk in [Quirk::HacksTheTests, Quirk::Verbose, Quirk::Lazy, Quirk::Cautious, Quirk::OverEngineer] {
        assert!(MODELS.iter().any(|m| m.quirk() == Some(quirk) && shown.contains(m.id)), "{quirk:?}");
    }
    assert!(shown.contains(NEWEST));
}

/// Nothing on it stands still for good, or for want of power, compute or people.
#[test]
fn everything_works() {
    let mut sim = test_map(1);
    let mut worked = BTreeSet::new();
    // the slowest recipe takes four minutes at full speed
    for _ in 0..450 {
        sim.run(20);
        worked.extend(machines(&sim).filter(|m| m.running || m.burn > 0.0 || m.flow.is_some()).map(|m| m.id));
    }
    let ids: Vec<u32> = machines(&sim).map(|m| m.id).collect();
    let mut idle = vec![];
    for id in ids {
        let m = sim.state().machine(id).unwrap().clone();
        let what = format!("{} {} {} at {},{}", building(m.ty).name, m.recipe.as_deref().unwrap_or(""), m.model.as_deref().unwrap_or(""), m.x, m.y);
        let def = work(&m);
        let says = machine_status(sim.world(), id).map(|s| s.message).unwrap_or_default();
        let only_supplies = def.output.is_none() && def.input.is_none() && def.sink.is_none() && !def.routes;
        // a trash waits for what never comes: a reject, or what doesn't fit straight on
        if m.ty != MachineType::Trash && !only_supplies && def.link.is_none() && !worked.contains(&id) {
            idle.push(format!("{what} never did anything: {says}"));
        }
        for (needs, line) in [(needs_power(def), LineType::PowerLine), (needs_compute(def), LineType::ComputeLine)] {
            let ratio = if needs { sim.network_of(id, line).map_or(0.0, |n| n.ratio) } else { 1.0 };
            if ratio < 0.999 {
                idle.push(format!("{what} has {ratio:.2} of its {line:?}"));
            }
        }
        if m.jammed || m.stall_ticks.is_some_and(|t| t > 1200) && def.labels_training.is_none() {
            idle.push(format!("{what} stands still: {says}"));
        }
    }
    assert!(idle.is_empty(), "{idle:#?}");
    let near = machines(&sim).filter(|m| building(m.ty).agent == Some(AgentRole::Coder)).map(|m| m.id).collect::<Vec<_>>();
    assert!(near.into_iter().any(|id| sim.world().management(id) > 1.0), "the corner office is far from every agent");
    for p in PRODUCTS.iter() {
        assert!(sim.state().stats.products_of(p.kind) > 0, "no {:?} was sold", p.kind);
    }
}

#[test]
fn it_can_be_saved() {
    let mut sim = test_map(1);
    sim.run(400);
    let mut again = Sim::deserialize(&sim.serialize()).unwrap();
    sim.run(200);
    again.run(200);
    assert_eq!(sim.state(), again.state());
}
