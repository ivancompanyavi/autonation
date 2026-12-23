//! Automating a job is for good (Ivan, 2026-12-23): people come back to it in a new building, so that has to
//! be possible in every round.

use autonation_sim::config::{LADDERS, MILESTONES, UPGRADES};
use autonation_sim::{ActionKind, CreateOptions, EntityType, MachineType, Sim};

/// A paid game on an open map, with the first `closed` rounds closed and every upgrade bought.
fn after(closed: usize) -> Sim {
    let mut sim = Sim::create(1, CreateOptions { tutorial: false, campaign: true, campus: false });
    let st = sim.state_mut();
    st.milestones_reached = MILESTONES.iter().take(closed).map(|m| m.index).collect();
    st.upgrades = UPGRADES.iter().map(|u| u.id.to_string()).collect();
    st.company.cash = 1e9;
    sim
}

fn at(sim: &mut Sim, x: i32, y: i32) -> (MachineType, bool) {
    let m = sim.entity_at(x, y, autonation_sim::Layer::Building).and_then(|e| e.as_machine().cloned()).expect("a building");
    (m.ty, m.approver)
}

#[test]
fn in_every_round_people_can_have_an_automated_job_back_in_a_new_building() {
    for closed in 0..=MILESTONES.len() {
        let mut sim = after(closed);
        for (i, ladder) in LADDERS.iter().enumerate() {
            let (x, y) = (10 + 10 * i as i32, 10);
            let first = &ladder[0];
            let place = ActionKind::Place { ty: first.ty.into(), x, y, dir: Some(1), model: None, tier: None };
            if !sim.buildable_types().contains(&EntityType::Machine(first.ty)) {
                assert!(closed < MILESTONES.len(), "{} never opens", first.title);
                continue;
            }
            sim.queue(place.clone());
            for _ in ladder.iter() {
                sim.queue(ActionKind::Automate { x, y });
            }
            sim.apply_pending();
            // as far as this round goes
            let top = ladder.iter().rev().find(|s| sim.buildable_types().contains(&EntityType::Machine(s.ty))).unwrap();
            assert_eq!(at(&mut sim, x, y), (top.ty, top.approver), "{} after {closed} rounds", first.title);
            sim.queue(ActionKind::Remove { x, y, layer: None });
            sim.queue(place);
            sim.apply_pending();
            assert_eq!(at(&mut sim, x, y), (first.ty, false), "{} after {closed} rounds", first.title);
        }
    }
}

#[test]
fn a_save_that_was_about_to_rehire_still_loads() {
    let mut sim = after(1);
    sim.queue(ActionKind::Automate { x: 1, y: 1 });
    let json = sim.serialize();
    let old = json.replace("\"kind\":\"automate\"", "\"kind\":\"rehire\"");
    assert_ne!(json, old);
    assert!(Sim::deserialize(&old).unwrap().state().pending.is_empty());
}
