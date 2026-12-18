use spike_sim::config::{BELT_TICKS, def};
use spike_sim::scenarios;
use spike_sim::*;

fn sim_with(f: impl FnOnce(&mut Sim)) -> Sim {
    let mut sim = Sim::new(scenarios::empty(7));
    f(&mut sim);
    sim.step();
    sim
}

#[test]
fn placing_checks_bounds_and_overlap() {
    let sim = sim_with(|s| s.queue(Action::Place { kind: Kind::Coder, x: 5, z: 5, dir: Dir::E }));
    assert!(sim.entity_at(6, 6).is_some(), "a coder covers 2x2 cells");
    assert_eq!(sim.can_place(Kind::Belt, 6, 5), Err(PlaceError::Occupied));
    assert_eq!(sim.can_place(Kind::Coder, -1, 0), Err(PlaceError::OutOfBounds));
    assert_eq!(sim.can_place(Kind::Coder, 47, 0), Err(PlaceError::OutOfBounds));
    assert_eq!(sim.can_place(Kind::Belt, 7, 7), Ok(()));
}

#[test]
fn remove_and_rotate_act_on_any_cell_of_a_building() {
    let mut sim = sim_with(|s| s.queue(Action::Place { kind: Kind::Coder, x: 5, z: 5, dir: Dir::E }));
    sim.queue(Action::Rotate { x: 6, z: 6 });
    sim.step();
    assert_eq!(sim.entity_at(5, 5).unwrap().dir, Dir::S);
    sim.queue(Action::Remove { x: 6, z: 5 });
    sim.step();
    assert!(sim.entity_at(5, 5).is_none());
}

#[test]
fn a_mine_feeds_a_belt_that_carries_data_one_cell_per_belt_cycle() {
    let mut sim = sim_with(|s| {
        s.queue(Action::Place { kind: Kind::DataMine, x: 0, z: 0, dir: Dir::E });
        for x in 2..6 {
            s.queue(Action::Place { kind: Kind::Belt, x, z: 0, dir: Dir::E });
        }
    });
    let mut waited = 0;
    while sim.items(0.0).is_empty() {
        sim.step();
        waited += 1;
    }
    assert!(waited <= def(Kind::DataMine).cycle_ticks + 1, "first data within one mine cycle");
    let first = sim.items(0.0)[0].clone();
    assert!((first.x - 2.0).abs() < 0.01, "enters at the near edge of the first belt: {first:?}");
    sim.run(BELT_TICKS as u64 * 2);
    let moved = sim.items(0.0).into_iter().find(|i| i.id == first.id).unwrap();
    assert!((moved.x - 4.0).abs() < 0.01, "two belt cycles = two cells: {moved:?}");
}

#[test]
fn a_belt_with_nowhere_to_go_blocks_and_backs_up() {
    let mut sim = sim_with(|s| {
        s.queue(Action::Place { kind: Kind::DataMine, x: 0, z: 0, dir: Dir::E });
        for x in 2..5 {
            s.queue(Action::Place { kind: Kind::Belt, x, z: 0, dir: Dir::E });
        }
    });
    sim.run(2000);
    assert_eq!(sim.items(0.0).len(), 3, "every belt holds one item");
    let last = sim.inspect_at(4, 0).unwrap();
    assert!(last.status.starts_with("Blocked"), "{}", last.status);
    assert!(sim.inspect_at(0, 0).unwrap().status.starts_with("Blocked"));
}

#[test]
fn the_sample_line_ships_and_rejects() {
    let mut sim = Sim::scenario("sample", 1).unwrap();
    sim.run(20 * 60 * 5);
    let s = sim.stats().clone();
    assert!(s.shipped > 50, "{s:?}");
    assert!(s.rejected > 0 && s.rejected == s.trashed, "rejects all reach the trash: {s:?}");
    assert!(s.bugs_in_production > 0, "fake-green blocks get past the reviewer: {s:?}");
    assert!(s.bugs_in_production < s.shipped);
}

#[test]
fn fake_green_blocks_look_fine_on_the_belt() {
    let mut sim = Sim::scenario("sample", 3).unwrap();
    let mut seen_fake = false;
    for _ in 0..20 * 60 * 3 {
        sim.step();
        for e in &sim.state().entities {
            if let Some(item) = e.input.first().filter(|_| e.kind == Kind::Belt) {
                if item.fake_green {
                    seen_fake = true;
                    let view = sim.items(0.0).into_iter().find(|v| v.id == item.id).unwrap();
                    assert!(!view.looks_defective);
                }
            }
        }
    }
    assert!(seen_fake);
}

#[test]
fn same_seed_and_actions_give_the_same_world() {
    let run = |seed| {
        let mut sim = Sim::scenario("stress", seed).unwrap();
        sim.run(500);
        sim.queue(Action::Remove { x: 5, z: 1 });
        sim.run(500);
        serde_json::to_string(sim.state()).unwrap()
    };
    assert_eq!(run(42), run(42));
    assert_ne!(run(42), run(43));
}

#[test]
fn state_round_trips_through_json() {
    let mut sim = Sim::scenario("sample", 9).unwrap();
    sim.run(700);
    let json = serde_json::to_string(sim.state()).unwrap();
    let back: State = serde_json::from_str(&json).unwrap();
    let mut a = Sim::new(back);
    sim.run(300);
    a.run(300);
    assert_eq!(sim.state(), a.state());
}

#[test]
fn stress_has_200_plus_entities_and_machines_are_solid() {
    let sim = Sim::scenario("stress", 1).unwrap();
    assert!(sim.state().entities.len() >= 200);
    assert!(sim.solid_height(2, 1).is_some(), "data mine is solid");
    assert!(sim.solid_height(4, 1).is_none(), "belts can be walked over");
}

#[test]
fn moods_follow_the_machine_state() {
    use spike_sim::inspect::mood;
    let mut sim = Sim::scenario("sample", 1).unwrap();
    sim.run(5);
    assert_eq!(mood(sim.entity_at(14, 22).unwrap()), Mood::Working, "the mine starts working at once");
    assert_eq!(mood(sim.entity_at(20, 22).unwrap()), Mood::Idle, "the coder waits for data");
    sim.queue(Action::Remove { x: 32, z: 22 });
    sim.run(20 * 60);
    assert_eq!(mood(sim.entity_at(26, 22).unwrap()), Mood::Blocked, "without Ship it the reviewer backs up");
}
