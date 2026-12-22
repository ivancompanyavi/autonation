//! The company grows through the campus: every area bought, every link used.

use autonation_sim::cash::{price_of, research_price};
use autonation_sim::config::{AREAS, building, milestone};
use autonation_sim::inspect::{machine_status, research_view};
use autonation_sim::links::link_of;
use autonation_sim::scenarios::{
    GarageLineOptions, campus_apps_actions, campus_company_actions, campus_platforms_actions, garage_line_actions, halls_line_actions, on_campus, seed_addition_actions,
    trained_campus,
};
use autonation_sim::types::RemoveLayer;
use autonation_sim::{Action, ActionKind, CreateOptions, EventLevel, ItemKind, Layer, MachineType, Sim};

fn build(sim: &mut Sim, what: &str, actions: Vec<Action>) {
    for a in actions {
        let said = a.clone();
        sim.queue(a);
        let bad: Vec<_> = sim.apply_pending().into_iter().filter(|e| e.level == EventLevel::Warn).map(|e| e.text).collect();
        assert!(bad.is_empty(), "{what}: {said:?}: {bad:?}");
    }
}

fn up_to_platforms() -> Vec<Action> {
    let mut a = garage_line_actions(&GarageLineOptions::default());
    a.extend(seed_addition_actions());
    a.extend(campus_apps_actions());
    a.extend(campus_platforms_actions());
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
    build(&mut trained_campus(1, vec![]), "company", campus_company_actions());
    build(&mut on_campus(1, vec![]), "halls", halls_line_actions());
}

#[test]
fn the_app_line_keeps_going() {
    let line = |seed| {
        let mut a = garage_line_actions(&GarageLineOptions::default());
        a.extend(seed_addition_actions());
        a.extend(campus_apps_actions());
        on_campus(seed, a)
    };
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
    keeps_going(|seed| trained_campus(seed, campus_company_actions()), ItemKind::Company, 1, 40_000);
}

fn run_until(sim: &mut Sim, max: u32, what: &str, done: impl Fn(&mut Sim) -> bool) {
    for _ in 0..max {
        if done(sim) {
            return;
        }
        sim.step();
    }
    let s = sim.state();
    panic!("{what}: not after {max} ticks, cash {}, products {:?}", s.company.cash, s.stats.products);
}

/// Saves up for `actions`, then builds them.
fn save_up_and_build(sim: &mut Sim, what: &str, actions: Vec<Action>) {
    let cost: f64 = actions
        .iter()
        .map(|a| if let ActionKind::Place { ty, tier, .. } = &a.kind { price_of(*ty, tier.unwrap_or(0) as usize) } else { 0.0 })
        .sum();
    run_until(sim, 400_000, what, |s| s.state().company.cash >= cost);
    build(sim, what, actions);
}

fn buy(sim: &mut Sim, upgrade: &str) {
    let price = research_view(sim.world()).upgrades.iter().find(|u| u.id == upgrade).unwrap_or_else(|| panic!("{upgrade} is for sale")).price;
    run_until(sim, 400_000, upgrade, |s| s.state().company.cash >= price);
    build(sim, upgrade, vec![Action::new(ActionKind::Buy { upgrade: upgrade.into() })]);
}

fn train(sim: &mut Sim, model: &str, (x, y): (i32, i32)) {
    let research = format!("train-{model}");
    run_until(sim, 400_000, model, |s| s.state().company.cash >= research_price(&research));
    build(sim, model, vec![Action::new(ActionKind::StartTraining { research, x, y })]);
    run_until(sim, 400_000, model, |s| s.state().model_unlocked(model));
}

fn close_round(sim: &mut Sim, index: u32) {
    let m = milestone(index).unwrap();
    run_until(sim, 400_000, m.round, |s| research_view(s.world()).pitch.unwrap().affordable);
    sim.queue(ActionKind::Pitch);
    sim.step();
    assert_eq!(sim.state().milestones_reached, (1..=index).collect::<Vec<_>>());
    println!("{} closed after {} minutes", m.round, sim.state().tick / 1200);
}

/// Takes down everything in the area.
fn clear(sim: &mut Sim, area: &str) {
    let a = AREAS.iter().find(|a| a.id == area).unwrap();
    for (layer, there) in [
        (RemoveLayer::Building, Layer::Building),
        (RemoveLayer::PowerLine, Layer::PowerLine),
        (RemoveLayer::ComputeLine, Layer::ComputeLine),
    ] {
        for y in a.row()..a.row() + a.height {
            for x in a.x..a.x + a.width {
                if sim.entity_at(x, y, there).is_some() {
                    sim.queue(ActionKind::Remove { x, y, layer: Some(layer) });
                    sim.apply_pending();
                }
            }
        }
    }
}

/// From an empty Garage to the IPO and the campus yard, buying and building only what the factory paid
/// for. Every area is bought and every kind of link carries something.
#[test]
fn playthrough() {
    let mut sim = Sim::create(11, CreateOptions { tutorial: false, campaign: true, campus: true });
    let mut used: Vec<MachineType> = vec![];
    let mut note_links = |sim: &Sim| {
        for m in sim.state().entities.values().filter_map(|e| e.as_machine()) {
            if link_of(m.ty.into()).is_some() && !used.contains(&m.ty) {
                used.push(m.ty);
            }
        }
    };
    // Garage: people make features, and the Garage is all there is
    buy(&mut sim, "mentoring");
    build(&mut sim, "the Garage line", garage_line_actions(&GarageLineOptions::default()));
    close_round(&mut sim, 1);

    // Seed: the office hall next door, for AI features
    buy(&mut sim, "office-hall");
    save_up_and_build(&mut sim, "the AI lab", seed_addition_actions());
    close_round(&mut sim, 2);

    // Series A: a second floor for the people, and apps in the hall
    buy(&mut sim, "second-floor");
    buy(&mut sim, "senior-track");
    buy(&mut sim, "copilot-licences");
    save_up_and_build(&mut sim, "the app line", campus_apps_actions());
    note_links(&sim);
    train(&mut sim, "2.0", (53, 12));
    close_round(&mut sim, 3);

    // Series B: platforms, in the annex
    buy(&mut sim, "annex");
    save_up_and_build(&mut sim, "the platform line", campus_platforms_actions());
    note_links(&sim);
    close_round(&mut sim, 4);

    // Series C: the data center, model 3.0, and one line over four areas with nobody in it
    buy(&mut sim, "data-center");
    buy(&mut sim, "fibre-compute");
    train(&mut sim, "3.0", (53, 12));
    let line = campus_company_actions();
    let cost: f64 = line.iter().map(|a| if let ActionKind::Place { ty, tier, .. } = &a.kind { price_of(*ty, tier.unwrap_or(0) as usize) } else { 0.0 }).sum();
    run_until(&mut sim, 400_000, "the company line", |s| s.state().company.cash >= cost);
    for area in ["office-hall", "second-floor", "annex"] {
        clear(&mut sim, area);
    }
    build(&mut sim, "the company line", line);
    note_links(&sim);
    close_round(&mut sim, 5);

    // the yard, once public
    buy(&mut sim, "campus-yard");
    assert!(AREAS.iter().filter(|a| a.for_sale).all(|a| sim.state().upgrades.iter().any(|u| u == a.id)));
    assert!(MachineType::ALL.into_iter().filter(|t| building(*t).link.is_some()).all(|t| used.contains(&t)), "{used:?}");
}
