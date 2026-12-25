//! People are hired once and work in posts (Design doc, "People are hired"): what a level changes, and where people
//! go when their post does.

use autonation_sim::config::{Level, building};
use autonation_sim::inspect::{machine_status, posts_view};
use autonation_sim::sprints::finish_sprints;
use autonation_sim::staff::{everybody, name_of};
use autonation_sim::{Action, ActionKind, CreateOptions, EventLevel, ItemKind, Layer, MachineType, Sim};

fn sandbox() -> Sim {
    Sim::create(1, CreateOptions::default())
}

fn campaign(rounds: u32) -> Sim {
    let mut sim = Sim::create(1, CreateOptions { tutorial: false, campaign: true, campus: false });
    sim.state_mut().company.cash = 1e6;
    sim.state_mut().milestones_reached = (1..=rounds).collect();
    finish_sprints(sim.state_mut());
    sim
}

/// The warnings it caused.
fn act(sim: &mut Sim, a: impl Into<Action>) -> Vec<String> {
    sim.queue(a);
    sim.apply_pending().into_iter().filter(|e| e.level == EventLevel::Warn).map(|e| e.text).collect()
}

fn put(sim: &mut Sim, ty: MachineType, x: i32) -> u32 {
    assert_eq!(act(sim, Action::place(ty, x, 5, 1)), Vec::<String>::new());
    sim.entity_at(x, 5, Layer::Building).unwrap().id()
}

fn hire(sim: &mut Sim, x: i32, level: Level) -> Vec<String> {
    act(sim, ActionKind::Hire { x, y: 5, level })
}

fn staff(sim: &Sim, id: u32) -> Vec<Level> {
    sim.state().machine(id).unwrap().staff.iter().map(|s| s.level).collect()
}

#[test]
fn nothing_happens_until_somebody_is_hired_and_the_level_is_the_speed() {
    let made = |level: Option<Level>| {
        let mut sim = sandbox();
        let id = put(&mut sim, MachineType::DesignStudio, 5);
        if let Some(l) = level {
            assert!(hire(&mut sim, 5, l).is_empty());
        }
        let mut made = 0;
        for _ in 0..300 {
            if sim.state().machine(id).unwrap().input.len() < 3 {
                let story = sim.world().new_item(ItemKind::Story);
                sim.state_mut().machine_mut(id).unwrap().input.push(story);
            }
            sim.run(10);
            made += sim.state_mut().machine_mut(id).unwrap().output.drain(..).count();
        }
        if level.is_none() {
            assert_eq!(machine_status(sim.world(), id).unwrap().state.key(), "no-staff");
        }
        made
    };
    assert_eq!(made(None), 0);
    let [junior, intermediate, senior, staff] = Level::ALL.map(|l| made(Some(l)));
    // what a level does in the same time, against an intermediate
    for (n, speed) in [(junior, 0.5), (senior, 1.5), (staff, 2.0)] {
        assert!((n as f64 - intermediate as f64 * speed).abs() <= 2.0, "{n} against {intermediate} x {speed}");
    }
}

#[test]
fn the_agency_is_paid_once_and_people_keep_their_name() {
    let mut sim = campaign(0);
    let id = put(&mut sim, MachineType::Office, 5);
    let cash = sim.state().company.cash;
    assert!(hire(&mut sim, 5, Level::Junior).is_empty());
    assert_eq!(cash - sim.state().company.cash, Level::Junior.def().price);
    let after = sim.state().company.cash;
    sim.run(5000);
    assert_eq!(sim.state().company.cash, after, "nobody has a salary");
    let v = posts_view(sim.world(), id).unwrap();
    assert_eq!((v.people[0].name, v.speed), (name_of(0), 0.5));
    // one post, and it is taken
    let said = hire(&mut sim, 5, Level::Junior);
    assert!(said[0].contains("taken"), "{said:?}");
    assert_eq!(sim.state().company.cash, after);
}

#[test]
fn better_people_come_with_the_sprints_and_a_review_takes_a_senior() {
    let mut sim = Sim::create(1, CreateOptions { tutorial: false, campaign: true, campus: false });
    sim.state_mut().company.cash = 1e6;
    let id = put(&mut sim, MachineType::Office, 5);
    let locked = |sim: &mut Sim, id| posts_view(sim.world(), id).unwrap().hire.into_iter().filter(|h| h.locked.is_some()).map(|h| h.level).collect::<Vec<_>>();
    assert!(locked(&mut sim, id).contains(&Level::Staff));
    let said = hire(&mut sim, 5, Level::Staff);
    assert!(said[0].starts_with("Hire & Sons has no staff engineer"), "{said:?}");
    let mut sim = campaign(2);
    let id = put(&mut sim, MachineType::SeniorDesk, 5);
    assert_eq!(locked(&mut sim, id), [Level::Junior, Level::Intermediate]);
    assert!(hire(&mut sim, 5, Level::Intermediate)[0].contains("senior or better"));
    assert!(hire(&mut sim, 5, Level::Senior).is_empty());
}

#[test]
fn people_move_wait_and_leave() {
    let mut sim = sandbox();
    let (a, b) = (put(&mut sim, MachineType::Office, 5), put(&mut sim, MachineType::Office, 8));
    hire(&mut sim, 5, Level::Senior);
    let who = sim.state().machine(a).unwrap().staff[0].id;
    // straight from one post to another
    assert!(act(&mut sim, ActionKind::Assign { x: 8, y: 5, worker: who }).is_empty());
    assert_eq!((staff(&sim, a), staff(&sim, b)), (vec![], vec![Level::Senior]));
    // to the bench, and back
    act(&mut sim, ActionKind::Relieve { worker: who });
    assert_eq!((staff(&sim, b).len(), sim.state().bench.len()), (0, 1));
    assert_eq!(posts_view(sim.world(), a).unwrap().bench[0].id, who);
    act(&mut sim, ActionKind::Undo);
    assert_eq!((staff(&sim, b).len(), sim.state().bench.len()), (1, 0));
    act(&mut sim, ActionKind::LetGo { worker: who });
    assert_eq!(everybody(sim.state()).count(), 0);
    assert_eq!(sim.state().stats.laid_off, Some(1));
}

#[test]
fn whoever_loses_their_building_waits_for_another_one() {
    let mut sim = campaign(1);
    put(&mut sim, MachineType::Office, 5);
    hire(&mut sim, 5, Level::Junior);
    let cash = sim.state().company.cash;
    act(&mut sim, ActionKind::Remove { x: 5, y: 5, layer: None });
    assert_eq!(sim.state().bench.len(), 1);
    assert_eq!(sim.state().company.cash - cash, building(MachineType::Office).price, "the agency gives nothing back");
    act(&mut sim, ActionKind::Undo);
    assert!(sim.state().bench.is_empty());
    let id = sim.entity_at(5, 5, Layer::Building).unwrap().id();
    assert_eq!(staff(&sim, id), [Level::Junior]);
}

#[test]
fn a_copilot_keeps_its_person_and_an_agent_sends_them_to_the_bench() {
    let mut sim = campaign(2);
    let id = put(&mut sim, MachineType::Office, 5);
    hire(&mut sim, 5, Level::Senior);
    act(&mut sim, ActionKind::Automate { x: 5, y: 5 });
    assert_eq!((sim.state().machine(id).unwrap().ty, staff(&sim, id).len()), (MachineType::CopilotDesk, 1));
    act(&mut sim, ActionKind::Automate { x: 5, y: 5 });
    let ty = sim.state().machine(id).unwrap().ty;
    assert_eq!(ty, MachineType::Coder);
    // nobody works in a coder pod
    assert_eq!((staff(&sim, id).len(), sim.state().bench.len()), (0, 1));
    assert!(posts_view(sim.world(), id).is_none());
}
