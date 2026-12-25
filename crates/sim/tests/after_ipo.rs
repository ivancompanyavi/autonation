//! After the IPO: training runs without end, faster and hungrier models, and the benchmark.

use autonation_sim::company::points_of;
use autonation_sim::config::{AFTER_IPO, BENCHMARK, MAIN_MODELS, MODELS, RESEARCH};
use autonation_sim::inspect::leaderboard_view;
use autonation_sim::scenarios::{after_ipo_line, after_ipo_line_actions, on_campus};
use autonation_sim::{Action, ActionKind, CreateOptions, EntityType, Item, ItemKind, Layer, LineType, MachineType, Sim};

const E: u8 = 1;

fn put(sim: &mut Sim, a: Action) -> u32 {
    let (x, y) = match a.kind {
        ActionKind::Place { x, y, .. } => (x, y),
        _ => unreachable!(),
    };
    sim.queue(a);
    sim.apply_pending();
    sim.entity_at(x, y, Layer::Building).expect("built").id()
}

/// A turbine hall and a GPU hall, with power and compute along row 13 (x 23 to 50) and around (40, 14).
fn powered(mut sim: Sim) -> Sim {
    sim.state_mut().unlocked_models = MODELS.iter().map(|m| m.id.to_string()).collect();
    for a in [Action::place(MachineType::TurbineHall, 23, 2, E), Action::place(MachineType::GpuHall, 28, 2, E)] {
        put(&mut sim, a);
    }
    for ty in [LineType::PowerLine, LineType::ComputeLine] {
        for (x0, y0, x1, y1) in [(26, 4, 26, 12), (27, 5, 28, 5), (30, 5, 30, 12), (23, 13, 50, 13), (39, 14, 39, 15), (39, 16, 42, 16)] {
            for (x, y) in (y0..=y1).flat_map(|y| (x0..=x1).map(move |x| (x, y))) {
                sim.queue(Action::place(EntityType::Line(ty), x, y, 0));
            }
        }
    }
    sim.apply_pending();
    let hall = sim.entity_at(23, 2, Layer::Building).unwrap().id();
    sim.state_mut().machine_mut(hall).unwrap().burn = 1e9;
    sim.run(2);
    sim
}

#[test]
fn every_training_run_costs_more_and_brings_less() {
    assert_eq!(MODELS.len(), MAIN_MODELS.len() + AFTER_IPO.models);
    let ids: Vec<_> = MODELS.iter().map(|m| m.id).take(6).collect();
    assert_eq!(ids, ["1.0", "2.0", "3.0", "4.0", "5.0", "6.0"]);
    for r in RESEARCH.windows(2) {
        assert!(r[1].price > r[0].price && r[1].compute_demand > r[0].compute_demand && r[1].ticks > r[0].ticks, "{}", r[1].id);
    }
    let points: Vec<f64> = MODELS.iter().map(|m| points_of(m.id)).collect();
    for p in points.windows(3) {
        assert!(p[2] > p[1] && p[2] - p[1] < p[1] - p[0] && p[2] < 100.0);
    }
    // a model is its speed and its compute, and the next one has more of both
    for m in MODELS.windows(2) {
        assert!(m[1].coder.cycle_ticks <= m[0].coder.cycle_ticks && m[1].coder.compute > m[0].coder.compute, "{}", m[1].id);
        assert!(m[1].reviewer.cycle_ticks <= m[0].reviewer.cycle_ticks && m[1].reviewer.compute > m[0].reviewer.compute, "{}", m[1].id);
    }
    for m in &MODELS[3..] {
        assert!(m.coder.cycle_ticks <= MAIN_MODELS[2].coder.cycle_ticks && m.coder.compute > MAIN_MODELS[2].coder.compute);
    }
}

#[test]
fn training_runs_come_one_after_the_other() {
    let mut sim = on_campus(1, vec![]);
    sim.state_mut().unlocked_models = MAIN_MODELS.iter().map(|m| m.id.to_string()).collect();
    sim.state_mut().completed_research = vec!["train-2.0".into(), "train-3.0".into()];
    assert!(sim.available_research().is_empty(), "not before the IPO");
    sim.state_mut().milestones_reached = vec![1, 2, 3, 4, 5];
    assert_eq!(sim.available_research(), ["train-4.0"]);
    sim.queue(ActionKind::StartTraining { research: "train-5.0".into(), x: 30, y: 5 });
    let said = sim.apply_pending();
    assert_eq!(said[0].text, "Model 5.0 training run starts from model 4.0: train that one first.");
    sim.state_mut().unlocked_models.push("4.0".into());
    sim.state_mut().completed_research.push("train-4.0".into());
    assert_eq!(sim.available_research(), ["train-5.0"]);
    // a game on an open map ends with the IPO
    sim.state_mut().campus = false;
    assert!(sim.available_research().is_empty());
}

#[test]
fn a_score_counts_once_the_model_has_kept_it_up_for_a_minute() {
    let mut sim = powered(on_campus(1, vec![]));
    let id = put(&mut sim, Action::place_model(MachineType::Coder, 40, 14, E, "3.0"));
    put(&mut sim, Action::place(EntityType::Belt, 41, 14, E));
    put(&mut sim, Action::place(MachineType::Trash, 42, 14, E));
    let work = |sim: &mut Sim, seconds: u32| -> Vec<String> {
        let mut said = vec![];
        for _ in 0..seconds {
            let m = sim.state_mut().machine_mut(id).unwrap();
            m.input = (0..4).map(|i| Item::new(900_000 + i, ItemKind::Data)).collect();
            said.extend(sim.run(20).into_iter().map(|e| e.text));
        }
        said
    };
    work(&mut sim, 90);
    assert!(leaderboard_view(sim.world()).is_none(), "nobody measures before the IPO");
    sim.state_mut().milestones_reached = vec![1, 2, 3, 4, 5];
    work(&mut sim, BENCHMARK.hold_seconds - 5);
    let v = leaderboard_view(sim.world()).unwrap();
    assert!(v.bests.is_empty() && v.trial.is_some() && v.standings.iter().all(|s| !s.ours), "{v:?}");
    let said = work(&mut sim, 10);
    assert!(said.iter().any(|s| s == "Model 3.0 scores 66.25 on the benchmark: first place, and a personal best."), "{said:?}");
    let v = leaderboard_view(sim.world()).unwrap();
    assert!(v.standings[0].ours && v.trial.is_none() && v.bests.len() == 1);

    // a rival answers after a while, once
    let said = work(&mut sim, BENCHMARK.rival_minutes as u32 * 60);
    assert_eq!(said.iter().filter(|s| s.contains("It is not ours")).count(), 1, "{said:?}");
    assert!(!leaderboard_view(sim.world()).unwrap().standings[0].ours);

    // a better model that goes short of compute scores nothing
    sim.state_mut().machine_mut(id).unwrap().model = Some("4.0".into());
    let gpus = sim.entity_at(28, 2, Layer::Building).unwrap().id();
    sim.queue(ActionKind::Remove { x: 28, y: 2, layer: None });
    work(&mut sim, 90);
    assert_eq!(leaderboard_view(sim.world()).unwrap().bests.len(), 1, "without {gpus}");
    let saved = sim.serialize();
    assert!(saved.contains("leaderboard"));
    put(&mut sim, Action::place(MachineType::GpuHall, 28, 2, E));
    work(&mut sim, 90);
    let v = leaderboard_view(sim.world()).unwrap();
    assert!(v.standings[0].ours && v.bests[0].0 == "4.0" && v.bests.len() == 2);
}

#[test]
fn the_line_after_the_ipo_runs_any_later_model() {
    for (model, features) in [("4.0", 100), ("5.0", 100), ("6.0", 100)] {
        let mut sim = after_ipo_line(3, model);
        let built: usize = after_ipo_line_actions(model).len();
        assert!(sim.state().entities.len() > built / 2);
        sim.run(40_000);
        let before = sim.state().stats.shipped;
        sim.run(12_000);
        let made = sim.state().stats.shipped - before;
        let v = leaderboard_view(sim.world()).unwrap();
        println!("{model}: {made} features in ten minutes, {:?}", v.bests);
        assert!(made >= features, "{model}: {made}");
        assert_eq!(v.bests.iter().map(|b| b.0.as_str()).collect::<Vec<_>>(), [model]);
    }
}
