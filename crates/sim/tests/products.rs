//! A product per round (Design doc: "Phase 2"): each is built out of the one before, sells for more,
//! and is what the round's pitch asks for on top of its price.

use autonation_sim::company::{feature_value, product_value};
use autonation_sim::config::{BUILDINGS, CASH, MILESTONES, PRODUCTS, building, milestone, product};
use autonation_sim::entities::accepts_kind;
use autonation_sim::inspect::{machine_status, products_view, research_view};
use autonation_sim::scenarios::{
    AI_LAB, GarageLineOptions, garage_line_actions, seed_addition_actions, seed_line,
};
use autonation_sim::stages::belts::ship;
use autonation_sim::{Action, ActionKind, CreateOptions, ItemKind, Layer, MachineType, Sim};

fn campaign() -> Sim {
    let mut sim = Sim::create(
        5,
        CreateOptions {
            tutorial: false,
            campaign: true,
        },
    );
    sim.state_mut().company.cash = 1e9;
    sim
}

fn ship_n(sim: &mut Sim, kind: ItemKind, n: u64) {
    for _ in 0..n {
        ship(sim.world(), kind);
    }
}

fn pitch(sim: &mut Sim) -> Vec<String> {
    sim.queue(ActionKind::Pitch);
    sim.step().into_iter().map(|e| e.text).collect()
}

fn build(sim: &mut Sim, actions: Vec<Action>) {
    for a in actions {
        sim.queue(a);
    }
    let problems: Vec<_> = sim
        .apply_pending()
        .into_iter()
        .filter(|e| e.level == autonation_sim::EventLevel::Warn)
        .collect();
    assert!(problems.is_empty(), "{problems:?}");
}

/// Buy something a player would save up for, then wait until `done`; the bank only ever holds what
/// the factory earned.
fn run_until(sim: &mut Sim, max: u32, what: &str, done: impl Fn(&mut Sim) -> bool) {
    for _ in 0..max {
        if done(sim) {
            return;
        }
        sim.step();
    }
    panic!(
        "{what}: not after {max} ticks, cash {}, products {:?}",
        sim.state().company.cash,
        sim.state().stats.products
    );
}

fn affordable(sim: &mut Sim) -> bool {
    research_view(sim.world()).pitch.unwrap().affordable
}

#[test]
fn the_tables_agree() {
    let mut last = 0.0;
    for p in PRODUCTS {
        assert!(accepts_kind(MachineType::ShipIt, p.kind), "Ship it takes {:?}", p.kind);
        assert!(p.value > last, "{:?} is worth more than the one before", p.kind);
        last = p.value;
        let maker = BUILDINGS.iter().find(|b| b.output == Some(p.kind)).expect("something makes it");
        // it sells for more than what goes into it
        let parts: f64 = maker
            .input
            .iter()
            .chain(maker.more_inputs)
            .map(|s| s.per_cycle * product(s.kind).map_or(0.0, |p| p.value))
            .sum();
        assert!(p.value > parts, "{:?}", p.kind);
    }
    // Ship it takes nothing else
    for kind in ItemKind::ALL {
        assert_eq!(accepts_kind(MachineType::ShipIt, kind), product(kind).is_some(), "{kind:?}");
    }
    // what a pitch asks for can be made before that round closes
    for m in MILESTONES {
        let Some(goal) = m.requires_product else { continue };
        let maker = BUILDINGS.iter().find(|b| b.output == Some(goal.kind)).unwrap();
        assert!(maker.requires_milestone.unwrap_or(0) < m.index, "{}", m.round);
    }
}

#[test]
fn later_products_sell_for_more() {
    let mut sim = campaign();
    let one = feature_value(sim.state());
    for p in PRODUCTS {
        let before = (sim.state().company.valuation, sim.state().company.cash);
        ship(sim.world(), p.kind);
        let c = &sim.state().company;
        assert_eq!(c.valuation - before.0, one * p.value);
        assert_eq!(c.cash - before.1, one * p.value * CASH.revenue_share);
        assert_eq!(product_value(sim.state(), p.kind), one * p.value);
    }
    let shown = products_view(sim.world());
    assert!(shown.iter().all(|p| p.shipped == 1 && p.revenue.unwrap() > 0.0));
    assert_eq!(sim.state().stats.shipped, PRODUCTS.len() as u64);
}

#[test]
fn a_pitch_waits_for_its_product() {
    let mut sim = campaign();
    let goal = milestone(1).unwrap().requires_product.unwrap();
    ship_n(&mut sim, goal.kind, goal.count - 1);
    let p = research_view(sim.world()).pitch.unwrap();
    assert!(!p.affordable);
    let want = p.product.unwrap();
    assert_eq!((want.shipped, want.count, want.ready, want.name), (goal.count - 1, goal.count, false, "Features"));
    let cash = sim.state().company.cash;
    let said = pitch(&mut sim);
    assert_eq!(said, ["Pitch the Seed round: ship 10 features during this round first, 9 so far."]);
    assert_eq!(sim.state().company.cash, cash, "a refused pitch costs nothing");
    ship_n(&mut sim, goal.kind, 1);
    assert!(affordable(&mut sim));
    assert_eq!(sim.milestone_progress().unwrap().product.unwrap().shipped, goal.count);
    pitch(&mut sim);
    assert_eq!(sim.state().milestones_reached, [1]);
}

#[test]
fn only_what_ships_during_the_round_counts() {
    let mut sim = campaign();
    // stock up on both products before the Seed round closes
    ship_n(&mut sim, ItemKind::Feature, 50);
    ship_n(&mut sim, ItemKind::AiFeature, 50);
    // two pitches at once: the second one finds an empty round
    sim.queue(ActionKind::Pitch);
    sim.queue(ActionKind::Pitch);
    sim.step();
    assert_eq!(sim.state().milestones_reached, [1]);
    let want = |sim: &mut Sim| research_view(sim.world()).pitch.unwrap().product.unwrap();
    assert_eq!(want(&mut sim).shipped, 0);
    ship_n(&mut sim, ItemKind::Feature, 5);
    assert_eq!(want(&mut sim).shipped, 0, "another product doesn't count");
    ship_n(&mut sim, ItemKind::AiFeature, 3);
    assert_eq!(want(&mut sim).shipped, 3);
}

#[test]
fn a_sandbox_asks_for_nothing() {
    let mut sim = Sim::create(1, CreateOptions::default());
    assert!(research_view(sim.world()).pitch.unwrap().product.is_none());
    pitch(&mut sim);
    assert_eq!(sim.state().milestones_reached, [1]);
}

#[test]
fn old_saves_keep_their_rounds_and_count_their_features() {
    let mut sim = campaign();
    ship_n(&mut sim, ItemKind::Feature, 30);
    pitch(&mut sim);
    ship_n(&mut sim, ItemKind::Feature, 7);
    let mut save: serde_json::Value = serde_json::from_str(&sim.serialize()).unwrap();
    // as saves were before there were several products
    save["stats"].as_object_mut().unwrap().remove("products");
    save["company"]["roundStart"].as_object_mut().unwrap().remove("products");
    let old = Sim::deserialize(&save.to_string()).unwrap();
    assert_eq!(old.state(), sim.state());

    // a round closed long ago stays closed, and the next one asks for its product from zero
    save["milestonesReached"] = serde_json::json!([1, 2, 3]);
    save["company"]["roundsSeen"] = serde_json::json!(3);
    let mut old = Sim::deserialize(&save.to_string()).unwrap();
    old.run(5);
    assert_eq!(old.state().milestones_reached, [1, 2, 3]);
    assert_eq!(research_view(old.world()).pitch.unwrap().round, "Series C");
}

#[test]
fn an_ai_lab_needs_compute() {
    let mut sim = seed_line(3);
    sim.run(6000);
    assert!(sim.state().stats.products_of(ItemKind::AiFeature) > 0);
    assert_eq!(sim.state().stats.products_of(ItemKind::Feature), 0, "every feature goes through the lab");
    // cut its compute line
    sim.queue(ActionKind::Remove {
        x: 17,
        y: 8,
        layer: Some(autonation_sim::types::RemoveLayer::ComputeLine),
    });
    sim.run(2);
    let made = sim.state().stats.produced_of(ItemKind::AiFeature);
    let lab = sim.entity_at(AI_LAB.x, AI_LAB.y, Layer::Building).unwrap().id();
    assert_eq!(machine_status(sim.world(), lab).unwrap().state.key(), "no-compute");
    sim.run(3000);
    assert_eq!(sim.state().stats.produced_of(ItemKind::AiFeature), made);
}

/// From an empty map with the starting cash to a closed Series A, buying and building only what the
/// factory paid for.
#[test]
fn playthrough_garage_to_series_a() {
    let mut sim = Sim::create(
        11,
        CreateOptions {
            tutorial: false,
            campaign: true,
        },
    );
    assert!(!sim.buildable_types().contains(&MachineType::AiLab.into()));
    sim.queue(ActionKind::Buy {
        upgrade: "mentoring".into(),
    });
    build(&mut sim, garage_line_actions(&GarageLineOptions::default()));
    run_until(&mut sim, 60_000, "Seed", affordable);
    pitch(&mut sim);
    assert_eq!(sim.state().milestones_reached, [1]);

    // features alone never close Series A, however rich the company gets
    let price = milestone(2).unwrap().price;
    let cost = building(MachineType::AiLab).price;
    assert!(sim.state().company.cash > cost);
    run_until(&mut sim, 60_000, "the cash for Series A", |s| s.state().company.cash >= price);
    assert!(!affordable(&mut sim));

    build(&mut sim, seed_addition_actions());
    run_until(&mut sim, 60_000, "Series A", affordable);
    assert!(sim.state().stats.products_of(ItemKind::AiFeature) >= 20);
    pitch(&mut sim);
    assert_eq!(sim.state().milestones_reached, [1, 2]);
    assert!(sim.buildable_types().contains(&MachineType::Coder.into()));
}
