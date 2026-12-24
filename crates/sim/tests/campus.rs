//! The company grows through the campus: every area bought, every link used.

mod player;

use autonation_sim::config::{AREAS, Level, SPRINTS, building};
use autonation_sim::inspect::machine_status;
use autonation_sim::links::link_of;
use autonation_sim::playthrough::rounds;
use autonation_sim::scenarios::{
    GarageLineOptions, boardroom_actions, campus_apps_actions, campus_company_actions, campus_demo_actions, campus_platforms_actions, garage_line_actions,
    hall_corner_actions, halls_line_actions, on_campus, seed_addition_actions, support_actions, trained_campus,
};
use autonation_sim::{Action, EventLevel, ItemKind, MachineType, Sim};
use player::Player;

fn build(sim: &mut Sim, what: &str, actions: Vec<Action>) {
    for a in actions {
        let said = a.clone();
        sim.queue(a);
        let bad: Vec<_> = sim.apply_pending().into_iter().filter(|e| e.level == EventLevel::Warn).map(|e| e.text).collect();
        assert!(bad.is_empty(), "{what}: {said:?}: {bad:?}");
    }
}

fn up_to_apps() -> Vec<Action> {
    let mut a = garage_line_actions(&GarageLineOptions::default());
    for more in [seed_addition_actions(), hall_corner_actions(), campus_apps_actions(), campus_demo_actions()] {
        a.extend(more);
    }
    a
}

fn up_to_platforms() -> Vec<Action> {
    let mut a = up_to_apps();
    a.extend(campus_platforms_actions());
    a.extend(support_actions(Level::Intermediate));
    a
}

fn company() -> Vec<Action> {
    let mut a = campus_company_actions();
    a.extend(boardroom_actions());
    a
}

/// `least` are made in the last `window` ticks, on two seeds.
fn keeps_going(line: impl Fn(u32) -> Sim, kind: ItemKind, least: u64, window: u32) {
    for seed in [3, 42] {
        let mut sim = line(seed);
        sim.run(40_000);
        let before = sim.state().stats.products_of(kind);
        sim.run(window);
        let made = sim.state().stats.products_of(kind) - before;
        let stuck: Vec<String> = sim.state().entities.values().filter_map(|e| e.as_machine().map(|m| (m.id, m.ty, m.x, m.y))).collect::<Vec<_>>()
            .into_iter()
            .filter_map(|(id, ty, x, y)| machine_status(sim.world(), id).filter(|s| s.state.key() != "working").map(|s| format!("{} {x},{y}: {}", ty.key(), s.message)))
            .collect();
        assert!(made >= least, "seed {seed}: {made} {kind:?} in the last {window} ticks\n{}", stuck.join("\n"));
    }
}

#[test]
fn every_layout_can_be_built() {
    build(&mut on_campus(1, vec![]), "platforms", up_to_platforms());
    build(&mut trained_campus(1, vec![]), "company", company());
    build(&mut on_campus(1, vec![]), "halls", halls_line_actions());
}

#[test]
fn the_app_line_keeps_going() {
    let line = |seed| on_campus(seed, up_to_apps());
    keeps_going(line, ItemKind::App, 8, 20_000);
}

#[test]
fn the_platform_line_keeps_going() {
    keeps_going(|seed| on_campus(seed, up_to_platforms()), ItemKind::Platform, 4, 20_000);
}

#[test]
fn the_halls_line_keeps_going() {
    keeps_going(|seed| on_campus(seed, halls_line_actions()), ItemKind::Feature, 40, 20_000);
    let mut sim = on_campus(42, halls_line_actions());
    sim.run(4000);
    let ids: Vec<_> = sim.state().entities.values().filter_map(|e| e.as_machine().map(|m| (m.id, m.ty))).collect();
    for ty in [MachineType::TurbineHall, MachineType::GpuHall, MachineType::Swarm, MachineType::Manager] {
        let (id, _) = *ids.iter().find(|(_, t)| *t == ty).expect("built");
        assert!(sim.world().speed_of(id) >= 1.0, "{ty:?} is short of something");
    }
}

#[test]
fn the_company_line_keeps_going() {
    // a company takes twenty minutes
    keeps_going(|seed| trained_campus(seed, company()), ItemKind::Company, 1, 40_000);
}

/// From an empty Garage to the IPO and the campus yard, in the steps of `playthrough.rs`, buying and building only
/// what the factory paid for. Every area is bought, every kind of link carries something, and everything that the
/// objectives of a sprint ask for has been done by its end.
#[test]
fn playthrough() {
    let mut p = Player::new(11, 0);
    let mut used: Vec<MachineType> = vec![];
    for steps in rounds() {
        for step in steps {
            p.play(step);
            for m in p.sim.state().entities.values().filter_map(|e| e.as_machine()) {
                if link_of(m.ty.into()).is_some() && !used.contains(&m.ty) {
                    used.push(m.ty);
                }
            }
        }
    }
    assert_eq!(p.sim.state().sprints.done.len(), SPRINTS.len());
    assert_eq!(p.undone, Vec::<String>::new(), "objectives that were left");
    // the yard, once public
    p.buy("campus-yard");
    assert!(AREAS.iter().filter(|a| a.for_sale).all(|a| p.sim.state().upgrades.iter().any(|u| u == a.id)));
    assert!(MachineType::ALL.into_iter().filter(|t| building(*t).link.is_some()).all(|t| used.contains(&t)), "{used:?}");
}
