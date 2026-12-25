//! How machines, belts and people move, headless: the parts the rigs name exist in the models, and the
//! movement follows what the sim reports.

use std::collections::HashSet;

use autonation_client::models::{ITEM_MODELS, fittings, item_model, machine_model};
use autonation_client::people::crew;
use autonation_client::scene::footprint_centre;
use autonation_client::motion::{Fume, Motion, Move, FLUE_TOP, belt_held, rig, vents};
use autonation_client::{Game, Start};
use autonation_sim::scenarios::{on_campus, series_a_line};
use autonation_sim::{Action, ActionKind, CreateOptions, Entity, EntityType, LineType, MachineType, Sim};
use glam::Vec3;

/// The names of a model's moving nodes.
fn moving_nodes(file: &str) -> HashSet<String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../game3d/assets").join(file);
    let gltf: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let names = gltf["nodes"].as_array().unwrap().iter().filter_map(|n| n["name"].as_str());
    names.filter(|n| n.starts_with("move_")).map(str::to_string).collect()
}

#[test]
fn rigs_and_models_name_the_same_parts() {
    for t in MachineType::ALL {
        let rig = rig(t);
        let named: HashSet<String> = rig.iter().map(|j| j.node.to_string()).collect();
        assert_eq!(named.len(), rig.len(), "{t:?} moves a part twice");
        assert_eq!(named, moving_nodes(machine_model(t).unwrap().file), "{t:?}");
        assert!(!rig.is_empty(), "{t:?} never moves");
    }
    for (kind, look) in ITEM_MODELS {
        // items only ride (people have a skeleton: tests/people.rs)
        assert!(moving_nodes(item_model(kind, look).file).is_empty(), "{kind:?}");
    }
}

fn id_of(sim: &Sim, ty: MachineType) -> u32 {
    sim.state().entities.values().find_map(|e| e.as_machine().filter(|m| m.ty == ty).map(|m| m.id)).unwrap()
}

/// Run the sim tick by tick, with the frames in between.
fn run(sim: &mut Sim, m: &mut Motion, ticks: u32) {
    for _ in 0..ticks {
        sim.step();
        for a in [0.0, 0.5] {
            m.update(sim, a);
        }
    }
}

const SPIN: Move = Move::Spin { axis: Vec3::Y, hz: 1.0 };

#[test]
fn a_working_machine_runs_and_a_stalled_one_comes_to_rest() {
    // the sample line where it was drawn, clear of the hall and its hoods
    let mut sim = series_a_line(42);
    let mut m = Motion::default();
    run(&mut sim, &mut m, 1200);
    let gen_ = id_of(&sim, MachineType::Generator);
    let before = m.gait(gen_).unwrap().clone();
    assert!(before.pace > 0.9, "burning coal at full speed");
    run(&mut sim, &mut m, 20);
    let after = m.gait(gen_).unwrap();
    assert!((after.worked - before.worked - 1.0).abs() < 0.05, "a second of work in a second");
    assert!(m.pose(gen_, Move::Lit).shown);
    assert!(!m.puffs(&sim).is_empty(), "its chimneys smoke");

    // Without coal it runs down, goes dark, and the last smoke drifts off.
    let coal: Vec<u32> = sim.state().entities.values().filter(|e| e.as_machine().is_some_and(|m| m.ty == MachineType::CoalMine)).map(|e| e.id()).collect();
    for id in coal {
        sim.state_mut().entities.remove(&id);
    }
    sim.invalidate();
    run(&mut sim, &mut m, 3000);
    let g = m.gait(gen_).unwrap();
    assert_eq!(g.pace, 0.0);
    assert!(!m.pose(gen_, Move::Lit).shown);
    assert!(!m.puffs(&sim).iter().any(|p| p.fume == Fume::Smoke));
    let still = m.pose(gen_, SPIN);
    run(&mut sim, &mut m, 20);
    assert_eq!(m.pose(gen_, SPIN), still, "nothing turns");
}

#[test]
fn a_machine_short_of_power_moves_slower() {
    // One generator for four servers.
    let mut sim = Sim::create(1, CreateOptions::default());
    let place = |ty: MachineType, x, y, dir| Action::place(ty, x, y, dir);
    let mut plan = vec![place(MachineType::CoalMine, 0, 2, 1), Action::place(EntityType::Belt, 2, 2, 1), place(MachineType::Generator, 3, 2, 1)];
    plan.extend((0..12).map(|y| Action::place(LineType::PowerLine, 5, y, 0)));
    // Facing south, a server's power port is on its west side, on the line.
    plan.extend((0..4).map(|i| place(MachineType::Server, 6, i * 3, 2)));
    for a in plan {
        sim.queue(a);
    }
    sim.apply_pending();
    let mut m = Motion::default();
    run(&mut sim, &mut m, 600);
    let server = id_of(&sim, MachineType::Server);
    let speed = sim.machine_speed(server) as f32;
    assert!(speed > 0.0 && speed < 1.0, "the servers are short of power ({speed})");
    let before = m.gait(server).unwrap().worked;
    run(&mut sim, &mut m, 20);
    let g = m.gait(server).unwrap();
    assert!((g.pace - speed).abs() < 0.05 && (g.worked - before - speed).abs() < 0.05, "moves at {}, works at {speed}", g.pace);
}

#[test]
fn a_cycle_only_runs_forward() {
    let mut g = Game::new(Start::Garage);
    let mut m = Motion::default();
    run(&mut g.sim, &mut m, 600);
    let desk = id_of(&g.sim, MachineType::Reception);
    let at = |m: &Motion| m.gait(desk).map(|g| g.cycles as f32 + g.cycle).unwrap();
    let (mut last, first) = (at(&m), at(&m));
    for _ in 0..800 {
        g.sim.step();
        for a in [0.0, 0.3, 0.6, 0.9] {
            m.update(&mut g.sim, a);
            let now = at(&m);
            assert!(now >= last - 1e-3 && now < last + 0.2, "jumped from {last} to {now}");
            last = now;
        }
    }
    assert!(last > first + 1.0, "it took a request");
}

#[test]
fn deliveries_rock_the_truck() {
    let mut g = Game::new(Start::Garage);
    let mut m = Motion::default();
    let ship = id_of(&g.sim, MachineType::ShipIt);
    let mut shows = 0;
    let mut on = false;
    for _ in 0..4000 {
        run(&mut g.sim, &mut m, 1);
        let now = m.pose(ship, Move::Alight).shown;
        shows += (now && !on) as u32;
        on = now;
    }
    let shipped = g.sim.state().machine(ship).unwrap().flow.as_ref().map_or(0, |f| f.inp.values().sum::<u64>());
    assert!(shipped > 0 && shows > 0 && shows as u64 <= shipped, "{shows} shows for {shipped} features");
}

#[test]
fn a_pause_stops_everything_and_a_loaded_game_starts_clean() {
    let mut sim = Start::SeriesA.sim();
    let mut m = Motion::default();
    run(&mut sim, &mut m, 900);
    let id = id_of(&sim, MachineType::Server);
    m.update(&mut sim, 0.0);
    let (a, belt) = (m.pose(id, SPIN), m.belt_run(0));
    m.update(&mut sim, 0.0);
    assert_eq!((m.pose(id, SPIN), m.belt_run(0)), (a, belt));
    // an earlier save: time runs backwards, and nothing breaks
    let mut early = Start::SeriesA.sim();
    early.run(20);
    m.update(&mut early, 0.0);
    assert!(m.gait(id_of(&early, MachineType::Server)).unwrap().worked >= 0.0);
}

#[test]
fn belts_run_at_their_tiers_speed_and_stop_under_what_waits() {
    let mut sim = Start::SeriesA.sim();
    let mut m = Motion::default();
    sim.run(1);
    m.update(&mut sim, 0.0);
    let a = m.belt_run(0);
    m.update(&mut sim, 1.0);
    // a basic belt takes 4 ticks a cell
    assert!((m.belt_run(0) - a - 0.25).abs() < 1e-3);
    sim.run(2400);
    let held: Vec<bool> = sim.state().entities.values().filter(|e| matches!(e, Entity::Belt(_))).map(belt_held).collect();
    assert!(held.contains(&true) && held.contains(&false), "some wait, some run");
}

#[test]
fn smoke_leaves_through_the_roof() {
    let mut m = Motion::default();
    // A generator in the Garage: no smoke gathers in the room.
    let coal_to_power = |x: i32, y: i32| {
        [Action::place(MachineType::CoalMine, x, y, 1), Action::place(EntityType::Belt, x + 2, y, 1), Action::place(MachineType::Generator, x + 3, y, 1)]
    };
    let mut sim = on_campus(1, coal_to_power(4, 4).to_vec());
    run(&mut sim, &mut m, 600);
    let id = id_of(&sim, MachineType::Generator);
    let spot = |sim: &Sim, id: u32| sim.state().machine(id).map(|m| footprint_centre(m.x, m.y, 2)).unwrap();
    assert_eq!(fittings(MachineType::Generator, spot(&sim, id), 0.0).len(), 1, "its chimneys go on through the roof");
    let smoke = |m: &Motion, sim: &Sim| -> Vec<_> { m.puffs(sim).into_iter().filter(|p| p.fume == Fume::Smoke).collect() };
    let puffs = smoke(&m, &sim);
    assert!(puffs.len() >= vents(MachineType::Generator).len());
    for p in &puffs {
        assert!(p.pos.y >= FLUE_TOP && (0.0..=1.0).contains(&p.thick) && p.size > 0.0, "{p:?}");
    }

    // The turbine hall has twice the chimneys, and so twice the flues.
    let twice = fittings(MachineType::TurbineHall, spot(&sim, id), 0.0);
    assert_eq!(twice.iter().map(|f| f.pos.x).collect::<Vec<_>>(), [-3.0, 3.0]);
    assert_eq!(vents(MachineType::TurbineHall).len(), 2 * vents(MachineType::Generator).len());

    // Under the second floor a hood takes it away.
    let mut sim = on_campus(1, coal_to_power(30, 4).to_vec());
    let mut m = Motion::default();
    run(&mut sim, &mut m, 900);
    let id = id_of(&sim, MachineType::Generator);
    assert_eq!(fittings(MachineType::Generator, spot(&sim, id), 0.0).len(), 1);
    assert!(smoke(&m, &sim).is_empty());

    // Outside, it leaves from the chimneys themselves.
    let mut sim = Sim::create(1, CreateOptions::default());
    for a in coal_to_power(30, 28) {
        sim.queue(a);
    }
    let mut m = Motion::default();
    run(&mut sim, &mut m, 900);
    let id = id_of(&sim, MachineType::Generator);
    assert!(fittings(MachineType::Generator, spot(&sim, id), 0.0).is_empty());
    let lowest = smoke(&m, &sim).iter().map(|p| p.pos.y).fold(f32::MAX, f32::min);
    assert!(lowest > 9.0 && lowest < 11.0, "from {lowest} m");
}

#[test]
fn a_chair_is_empty_until_somebody_is_hired() {
    use autonation_sim::config::Level;
    use autonation_client::people::looks;
    let mut sim = Sim::create(1, CreateOptions::default());
    sim.queue(Action::place(MachineType::Lab, 4, 4, 0));
    sim.apply_pending();
    let id = id_of(&sim, MachineType::Lab);
    let files = |sim: &Sim| crew(sim.state().machine(id).unwrap()).iter().map(|w| w.file).collect::<Vec<_>>();
    assert!(files(&sim).is_empty());
    for level in [Level::Senior, Level::Junior] {
        sim.queue(Action::new(ActionKind::Hire { x: 4, y: 4, level }));
    }
    sim.apply_pending();
    assert_eq!(files(&sim), [looks(Level::Senior), looks(Level::Junior)], "one in each chair, and one sees who is good");
    let mut m = Motion::default();
    run(&mut sim, &mut m, 40);
    let there = crew(sim.state().machine(id).unwrap());
    assert!(there.iter().all(|w| m.worker(id, w).is_some()));
    assert_eq!(m.worker(9999, &there[0]), None);
}

#[test]
fn a_client_watches_the_demo_whoever_gives_it() {
    let mut sim = Sim::create(1, CreateOptions::default());
    sim.queue(Action::place(MachineType::DemoRoom, 4, 4, 0));
    sim.apply_pending();
    let id = id_of(&sim, MachineType::DemoRoom);
    let there = |sim: &Sim| crew(sim.state().machine(id).unwrap());
    let clients = there(&sim);
    assert_eq!(clients.len(), 2, "they come before anybody is hired");
    sim.queue(Action::new(ActionKind::Hire { x: 4, y: 4, level: autonation_sim::config::Level::Junior }));
    sim.apply_pending();
    let all = there(&sim);
    assert_eq!((all.len(), &all[1..]), (3, &clients[..]));
    let mut m = Motion::default();
    run(&mut sim, &mut m, 40);
    assert!(all.iter().all(|w| m.worker(id, w).is_some()), "nobody is left without a pose");
}
