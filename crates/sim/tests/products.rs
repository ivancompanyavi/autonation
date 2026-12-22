//! A product per round (Design doc: "Phase 2"): each is built out of the one before, sells for more,
//! and is what the round's pitch asks for on top of its price.

use autonation_sim::cash::price_of;
use autonation_sim::company::{feature_value, product_value};
use autonation_sim::config::{BUILDINGS, CASH, MILESTONES, PRODUCTS, building, milestone, product};
use autonation_sim::entities::accepts_kind;
use autonation_sim::inspect::{machine_status, products_view, research_view};
use autonation_sim::scenarios::{
    AI_LAB, At, GarageLineOptions, PRODUCT_LINE, garage_line_actions, moved, product_line,
    product_line_actions, seed_addition_actions, seed_line, series_a_line,
};
use autonation_sim::stages::belts::ship;
use autonation_sim::{
    Action, ActionKind, CreateOptions, Entity, EntityType, EventLevel, Item, ItemKind, Layer, LineType,
    MachineType, Sim,
};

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

fn status(sim: &mut Sim, at: At) -> String {
    let id = sim.entity_at(at.x, at.y, Layer::Building).unwrap().id();
    machine_status(sim.world(), id).unwrap().state.key().to_string()
}

fn code(sim: &mut Sim, defective: bool, fake_green: bool) -> Item {
    let mut item = sim.world().new_item(ItemKind::Code);
    item.defective = defective;
    item.fake_green = fake_green;
    item
}

/// A powered eval bench at (10, 10) with a belt on each port, fed by hand.
fn bench(report_belt: bool) -> (Sim, u32) {
    let mut sim = Sim::create(1, CreateOptions::default());
    let mut a = vec![
        Action::place(MachineType::EvalBench, 10, 10, 1),
        Action::place(MachineType::CoalMine, 2, 2, 1),
        Action::place(MachineType::Generator, 5, 2, 1),
        Action::place(MachineType::Server, 10, 14, 1),
        // the code goes on to a trash, the rejects to another
        Action::place(EntityType::Belt, 12, 11, 1),
        Action::place(MachineType::Trash, 13, 11, 1),
        Action::place(EntityType::Belt, 10, 12, 3),
        Action::place(MachineType::Trash, 9, 12, 3),
        Action::place(EntityType::Belt, 4, 2, 1),
    ];
    if report_belt {
        a.push(Action::place(EntityType::Belt, 10, 9, 0));
        a.push(Action::place(MachineType::Trash, 10, 8, 0));
    }
    let mut lines = |ty: LineType, cells: Vec<(i32, i32)>| {
        a.extend(cells.into_iter().map(|(x, y)| Action::place(EntityType::from(ty), x, y, 1)));
    };
    lines(LineType::PowerLine, (7..=14).map(|x| (x, 3)).collect());
    lines(LineType::PowerLine, (4..=16).map(|y| (14, y)).collect());
    lines(LineType::PowerLine, vec![(11, 9), (12, 9), (13, 9), (10, 16), (11, 16), (12, 16), (13, 16)]);
    lines(LineType::ComputeLine, vec![(11, 12), (11, 13), (12, 13), (12, 14), (12, 15), (12, 16), (11, 16)]);
    build(&mut sim, a);
    sim.run(100);
    let id = sim.entity_at(10, 10, Layer::Building).unwrap().id();
    assert_eq!(machine_status(sim.world(), id).unwrap().state.key(), "starved");
    (sim, id)
}

fn test_blocks(sim: &mut Sim, id: u32, blocks: Vec<Item>) {
    for b in blocks {
        sim.state_mut().machine_mut(id).unwrap().input.push(b);
        sim.run(30);
    }
}

#[test]
fn an_eval_bench_exposes_fake_green_blocks_and_writes_reports() {
    let (mut sim, id) = bench(true);
    let fake = code(&mut sim, true, true);
    sim.state_mut().machine_mut(id).unwrap().input.push(fake);
    let reject = loop {
        sim.step();
        let belt = sim.entity_at(10, 12, Layer::Building).unwrap();
        if let Entity::Belt(b) = belt
            && let Some(item) = &b.item
        {
            break item.clone();
        }
        assert!(sim.state().tick < 1000, "the fake-green block is rejected");
    };
    assert!(reject.defective && !reject.fake_green, "it no longer looks good");
    let bad = code(&mut sim, true, false);
    let good: Vec<Item> = (0..17).map(|_| code(&mut sim, false, false)).collect();
    test_blocks(&mut sim, id, vec![bad]);
    test_blocks(&mut sim, id, good);
    let stats = |sim: &Sim| (sim.state().stats.rejected, sim.state().stats.produced_of(ItemKind::EvalReport));
    assert_eq!(stats(&sim), (2, 0));
    let last = code(&mut sim, false, false);
    test_blocks(&mut sim, id, vec![last]);
    assert_eq!(stats(&sim), (2, 1), "one report for 20 blocks");
    assert_eq!(sim.state().machine(id).unwrap().flow.as_ref().unwrap().out["code"], 18);
}

#[test]
fn reports_nobody_wants_never_hold_up_the_code() {
    let (mut sim, id) = bench(false);
    let blocks = (0..130).map(|_| code(&mut sim, false, false)).collect();
    test_blocks(&mut sim, id, blocks);
    let m = sim.state().machine(id).unwrap();
    assert_eq!(m.output.len(), building(MachineType::EvalBench).storage.unwrap());
    assert_eq!(m.flow.as_ref().unwrap().out["code"], 130);
}

#[test]
fn an_integration_desk_wants_reviewed_code() {
    let mut sim = campaign();
    sim.state_mut().milestones_reached = vec![1, 2];
    let at = PRODUCT_LINE.integration_desk;
    build(
        &mut sim,
        vec![
            Action::place(MachineType::IntegrationDesk, at.x, at.y, 1),
            Action::place(EntityType::Belt, at.x - 1, at.y, 1),
        ],
    );
    let block = code(&mut sim, false, false);
    let belt = sim.entity_at(at.x - 1, at.y, Layer::Building).unwrap().id();
    sim.state_mut().belt_mut(belt).unwrap().item = Some(block);
    let said: Vec<String> = sim.run(20).into_iter().map(|e| e.text).collect();
    assert!(said.iter().any(|t| t.starts_with("Integration desk jammed on a code block nobody reviewed")), "{said:?}");
    assert_eq!(status(&mut sim, at), "jammed");
}

#[test]
fn the_sample_lines_keep_going() {
    // two seeds, long enough for a slow pile-up of people or bugs to show
    for seed in [3, 42] {
        for (mut sim, kind, least) in [
            (series_a_line(seed), ItemKind::Feature, 40),
            (product_line(seed, false), ItemKind::App, 8),
            (product_line(seed, true), ItemKind::Platform, 4),
        ] {
            sim.run(40_000);
            let before = sim.state().stats.products_of(kind);
            sim.run(20_000);
            let made = sim.state().stats.products_of(kind) - before;
            assert!(made >= least, "seed {seed}: {made} {kind:?} in the last 20,000 ticks");
        }
    }
}

/// What building all of it costs.
fn cost(actions: &[Action]) -> f64 {
    actions
        .iter()
        .map(|a| match &a.kind {
            ActionKind::Place { ty, tier, .. } => price_of(*ty, tier.unwrap_or(0) as usize),
            _ => 0.0,
        })
        .sum()
}

/// Wait until the bank holds what `actions` cost, then build them.
fn save_up_and_build(sim: &mut Sim, what: &str, actions: Vec<Action>) {
    let cost = cost(&actions);
    run_until(sim, 200_000, what, |s| s.state().company.cash >= cost);
    build(sim, actions);
}

fn buy(sim: &mut Sim, upgrade: &str) {
    sim.queue(ActionKind::Buy { upgrade: upgrade.into() });
    let said: Vec<String> = sim.step().into_iter().filter(|e| e.level == EventLevel::Warn).map(|e| e.text).collect();
    assert!(said.is_empty(), "{said:?}");
}

/// Waits for what the pitch wants, checks that its product was made in this round, and closes it.
fn close_round(sim: &mut Sim, index: u32) {
    let m = milestone(index).unwrap();
    run_until(sim, 200_000, m.round, affordable);
    let goal = m.requires_product.unwrap();
    assert!(sim.state().stats.products_of(goal.kind) >= goal.count);
    pitch(sim);
    assert_eq!(sim.state().milestones_reached, (1..=index).collect::<Vec<_>>());
}

/// From an empty map with the starting cash, round after round, buying and building only what the
/// factory paid for.
#[test]
fn playthrough() {
    let mut sim = Sim::create(
        11,
        CreateOptions {
            tutorial: false,
            campaign: true,
        },
    );
    // Garage: people make features
    assert!(!sim.buildable_types().contains(&MachineType::AiLab.into()));
    buy(&mut sim, "mentoring");
    build(&mut sim, garage_line_actions(&GarageLineOptions::default()));
    close_round(&mut sim, 1);

    // Seed: features alone never close Series A, however rich the company gets
    let price = milestone(2).unwrap().price;
    run_until(&mut sim, 60_000, "the cash for Series A", |s| s.state().company.cash >= price);
    assert!(!affordable(&mut sim));
    build(&mut sim, seed_addition_actions());
    close_round(&mut sim, 2);

    // Series A: a new line, with a reviewer, that makes apps; and model 2.0
    assert!(sim.buildable_types().contains(&MachineType::AppStudio.into()));
    buy(&mut sim, "senior-track");
    buy(&mut sim, "copilot-licences");
    save_up_and_build(&mut sim, "the app line", moved(product_line_actions(false), 0, 14));
    run_until(&mut sim, 100_000, "the training run", |s| s.state().company.cash >= 200_000.0);
    sim.queue(ActionKind::StartTraining {
        research: "train-2.0".into(),
        x: 35,
        y: 14 + 9,
    });
    run_until(&mut sim, 60_000, "model 2.0", |s| s.state().model_unlocked("2.0"));
    close_round(&mut sim, 3);

    // Series B: platforms
    assert!(sim.buildable_types().contains(&MachineType::PlatformTeam.into()));
    save_up_and_build(&mut sim, "the platform line", moved(product_line_actions(true), 0, 34));
    close_round(&mut sim, 4);
}
