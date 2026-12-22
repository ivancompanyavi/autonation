//! The campus (Design doc: "Phase 3"): areas bought round by round, and building only inside them.

use std::collections::HashSet;

use autonation_sim::areas::{Ground, area, area_at, areas_for_sale, ground, owns_area};
use autonation_sim::cash::price_of;
use autonation_sim::config::{AREAS, CAMPUS_HEIGHT, CAMPUS_WIDTH, GATES, LEVEL_ROWS, MILESTONES, UPGRADES, UpgradeEffect, upgrade_def};
use autonation_sim::inspect::{placement_view, research_view};
use autonation_sim::scenarios::{GarageLineOptions, garage_line_actions, moved, on_campus, product_line_actions, seed_addition_actions, series_a_line_actions};
use autonation_sim::types::{ActionKind, LineType};
use autonation_sim::{Action, CreateOptions, EntityType, EventLevel, MachineType, Sim};

fn campaign(campus: bool) -> Sim {
    let mut sim = Sim::create(5, CreateOptions { tutorial: false, campaign: true, campus });
    sim.state_mut().company.cash = 1e9;
    sim
}

/// Queue and apply; the warnings that came back.
fn act(sim: &mut Sim, a: impl Into<Action>) -> Vec<String> {
    sim.queue(a);
    sim.apply_pending().into_iter().filter(|e| e.level == EventLevel::Warn).map(|e| e.text).collect()
}

fn trash(x: i32, y: i32) -> Action {
    Action::place(MachineType::Trash, x, y, 1)
}

fn belt(x: i32, y: i32) -> Action {
    Action::place(EntityType::Belt, x, y, 1)
}

fn buy(id: &str) -> Action {
    Action::new(ActionKind::Buy { upgrade: id.into() })
}

#[test]
fn the_tables_agree() {
    assert_eq!(AREAS.iter().filter(|a| !a.for_sale).map(|a| a.id).collect::<Vec<_>>(), ["garage"]);
    let mut taken = HashSet::new();
    for a in AREAS {
        assert!(a.x + a.width <= CAMPUS_WIDTH && a.y + a.height < LEVEL_ROWS && a.row() + a.height <= CAMPUS_HEIGHT, "{}", a.id);
        for y in a.row()..a.row() + a.height {
            for x in a.x..a.x + a.width {
                assert!(taken.insert((x, y)), "{} overlaps another area at {x}, {y}", a.id);
            }
        }
        // sold by the upgrade of the same id
        let sold = upgrade_def(a.id).map(|u| u.effect);
        assert_eq!(sold, a.for_sale.then_some(UpgradeEffect::Area { area: a.id }));
    }
    // areas never touch: walls or a gate stand between them
    for a in AREAS {
        for b in AREAS.iter().filter(|b| b.id != a.id && b.level == a.level) {
            let gap = |p: i32, pl: i32, q: i32, ql: i32| (q - (p + pl)).max(p - (q + ql));
            assert!(gap(a.x, a.width, b.x, b.width).max(gap(a.y, a.height, b.y, b.height)) >= 3, "{} and {}", a.id, b.id);
        }
    }
    // one area per round, each dearer than the one before
    let sales: Vec<_> = UPGRADES.iter().filter(|u| matches!(u.effect, UpgradeEffect::Area { .. })).collect();
    assert_eq!(sales.iter().map(|u| u.requires_milestone).collect::<Vec<_>>(), MILESTONES.iter().map(|m| m.index).collect::<Vec<_>>());
    assert!(sales.windows(2).all(|w| w[0].price < w[1].price));
    // each gate runs all the way from one area to the other
    for g in GATES {
        let [a, b] = g.between.map(|id| area(id).unwrap());
        assert!((0..g.width * g.height).all(|i| area_at(g.x + i % g.width, g.y + i / g.width).is_none()));
        let beside = |x, y| area_at(x, y).map(|a| a.id);
        let ends = if g.x == a.x + a.width {
            [beside(g.x - 1, g.y), beside(g.x + g.width, g.y + g.height - 1)]
        } else {
            [beside(g.x, g.y - 1), beside(g.x + g.width - 1, g.y + g.height)]
        };
        assert_eq!(ends, [Some(a.id), Some(b.id)]);
    }
}

#[test]
fn a_garage_line_fills_most_of_the_garage() {
    let sim = on_campus(1, garage_line_actions(&GarageLineOptions::default()));
    let x = sim.state().entities.values().map(|e| e.x()).max().unwrap() + 2;
    let y = sim.state().entities.values().map(|e| e.y()).max().unwrap() + 2;
    let g = area("garage").unwrap();
    assert!(x <= g.width && y <= g.height);
    assert!(x * y * 10 >= g.width * g.height * 7, "{x} x {y} of {} x {}", g.width, g.height);
}

#[test]
fn building_stays_inside_the_areas_the_company_owns() {
    let mut sim = campaign(true);
    assert!(act(&mut sim, belt(19, 9)).is_empty());
    assert_eq!(act(&mut sim, belt(20, 9)), ["The wall is in the way"]);
    assert_eq!(act(&mut sim, belt(20, 4)), ["The wall is in the way"], "a gate opens with the area behind it");
    assert_eq!(act(&mut sim, belt(23, 4)), ["That area is not yours yet: buy it in Research"]);
    assert_eq!(act(&mut sim, belt(23, 4 + LEVEL_ROWS)), ["That area is not yours yet: buy it in Research"]);
    // a building half through the wall, cell by cell
    sim.state_mut().milestones_reached.push(1);
    let v = placement_view(sim.world(), MachineType::ShipIt.into(), 19, 7, 0);
    assert_eq!(v.problems, ["The wall is in the way"]);
    assert_eq!(v.cells.iter().map(|c| c.free).collect::<Vec<_>>(), [true, false, true, false]);

    let cash = sim.state().company.cash;
    assert!(act(&mut sim, buy("office-hall")).is_empty());
    assert_eq!(cash - sim.state().company.cash, upgrade_def("office-hall").unwrap().price);
    assert!(act(&mut sim, belt(23, 4)).is_empty());
    // through the gate: belts and lines, nothing solid
    for a in [belt(21, 4), Action::place(LineType::PowerLine, 21, 5, 1), Action::place(LineType::ComputeLine, 22, 6, 1)] {
        assert!(act(&mut sim, a).is_empty());
    }
    assert_eq!(act(&mut sim, trash(21, 3)), ["That would block the gate"]);
    assert_eq!(act(&mut sim, belt(21, 7)), ["The wall is in the way"]);
}

#[test]
fn each_round_offers_an_area() {
    let mut sim = campaign(true);
    assert!(areas_for_sale(sim.state()).is_empty());
    assert_eq!(act(&mut sim, buy("office-hall")), ["Office hall opens with the Seed round."]);
    for (m, a) in MILESTONES.iter().zip(AREAS.iter().filter(|a| a.for_sale)) {
        sim.state_mut().milestones_reached.push(m.index);
        assert_eq!(areas_for_sale(sim.state()).iter().map(|a| a.id).collect::<Vec<_>>(), [a.id]);
        assert!(!owns_area(sim.state(), a));
        assert!(act(&mut sim, buy(a.id)).is_empty());
        assert!(owns_area(sim.state(), a));
        assert!(act(&mut sim, trash(a.x, a.row())).is_empty(), "{}", a.id);
        assert!(act(&mut sim, trash(a.x + a.width - 1, a.row() + a.height - 1)).is_empty(), "{}", a.id);
    }
    assert!(areas_for_sale(sim.state()).is_empty());
}

#[test]
fn a_sandbox_owns_the_campus_and_an_open_map_has_none() {
    let mut sim = on_campus(1, vec![]);
    let floor = ground(sim.state()).into_iter().filter(|g| *g == Ground::Floor).count() as i32;
    assert_eq!(floor, AREAS.iter().map(|a| a.width * a.height).sum::<i32>());
    assert!(act(&mut sim, trash(70, 5 + LEVEL_ROWS)).is_empty());

    let mut open = campaign(false);
    assert!(act(&mut open, trash(21, 9)).is_empty());
    let areas = |sim: &mut Sim| research_view(sim.world()).upgrades.iter().filter(|u| area(u.id).is_some()).count();
    assert_eq!(areas(&mut open), 0);
    assert_eq!(act(&mut open, buy("office-hall")), ["Unknown upgrade office-hall."]);
    assert_eq!(areas(&mut campaign(true)), 5);
    assert!(!open.serialize().contains("campus"));
}

#[test]
fn moving_and_reconnecting_keep_off_the_walls() {
    let mut sim = on_campus(1, vec![trash(18, 8), belt(17, 8), Action::place(EntityType::Belt, 16, 8, 1)]);
    let shift = |x0, x1, dx, dy| ActionKind::Move { x0, y0: 8, x1, y1: 8, dx, dy, reconnect: None };
    assert!(!sim.can_move(18, 8, 18, 8, 2, 0));
    assert_eq!(act(&mut sim, shift(18, 18, 2, 0)), ["Can't move there: it's blocked or off the map."]);
    // into the hall: the belt finds its way through the gate, over no wall
    assert!(act(&mut sim, shift(18, 18, 8, 0)).is_empty());
    let cells = ground(sim.state());
    let mut through = 0;
    for e in sim.state().entities.values() {
        let g = cells[(e.y() * CAMPUS_WIDTH + e.x()) as usize];
        assert_ne!(g, Ground::Closed, "at {}, {}", e.x(), e.y());
        through += (g == Ground::Gate) as u32;
    }
    assert_eq!(through, 3);
}

/// `actions` in a paid game on the open map, as the game was before the campus.
fn old_save(actions: Vec<Action>, rounds: &[u32]) -> Sim {
    let mut sim = campaign(false);
    sim.state_mut().milestones_reached = rounds.to_vec();
    for u in ["mentoring", "senior-track", "copilot-licences"] {
        sim.state_mut().upgrades.push(u.into());
    }
    for a in actions {
        assert!(act(&mut sim, a).is_empty());
    }
    sim
}

#[test]
fn old_saves_move_into_the_garage() {
    let old = old_save(garage_line_actions(&GarageLineOptions::default()), &[]);
    let (sim, homeless) = Sim::deserialize_on_campus(&old.serialize()).unwrap();
    assert_eq!(homeless, 0);
    assert_eq!(sim.state().entities, old.state().entities);
    assert_eq!((sim.state().width, sim.state().height), (CAMPUS_WIDTH, CAMPUS_HEIGHT));
    // built somewhere out in the yard: the whole line moves, as it stood
    let far = old_save(moved(garage_line_actions(&GarageLineOptions::default()), 30, 40), &[]);
    let (mut sim, homeless) = Sim::deserialize_on_campus(&far.serialize()).unwrap();
    assert_eq!((homeless, sim.state().entities.len()), (0, old.state().entities.len()));
    assert!(sim.state().entities.values().all(|e| area_at(e.x(), e.y()).unwrap().id == "garage"));
    sim.run(4000);
    assert!(sim.state().stats.shipped > 0);
    // loading it again changes nothing
    let saved = sim.serialize();
    let (again, homeless) = Sim::deserialize_on_campus(&saved).unwrap();
    assert_eq!((again.serialize(), homeless), (saved, 0));
}

#[test]
fn an_old_save_gets_the_areas_of_the_rounds_it_closed() {
    // too big for the Garage, but the Seed round is closed: it goes to the hall
    let old = old_save(series_a_line_actions(), &[1, 2]);
    let (sim, homeless) = Sim::deserialize_on_campus(&old.serialize()).unwrap();
    assert_eq!(homeless, 0);
    assert!(sim.state().entities.values().all(|e| area_at(e.x(), e.y()).unwrap().id == "office-hall"));
    assert!(sim.state().upgrades.contains(&"second-floor".into()) && !sim.state().upgrades.contains(&"annex".into()));
}

#[test]
fn what_fits_nowhere_is_refunded() {
    let old = old_save(moved(product_line_actions(true), 0, 14), &[1, 2, 3]);
    let (sim, homeless) = Sim::deserialize_on_campus(&old.serialize()).unwrap();
    assert!(homeless > 0);
    assert_eq!(sim.state().entities.len() + homeless, old.state().entities.len());
    let worth = |sim: &Sim| sim.state().company.cash + sim.state().entities.values().map(|e| e.paid().unwrap_or(0.0)).sum::<f64>();
    assert_eq!(worth(&sim), worth(&old));
    let cells = ground(sim.state());
    assert!(sim.state().entities.values().all(|e| cells[(e.y() * CAMPUS_WIDTH + e.x()) as usize] != Ground::Closed));
}

/// The first two rounds with only what the company earns: the Garage, then the hall next door.
#[test]
fn the_company_grows_into_the_hall() {
    let mut sim = Sim::create(11, CreateOptions { tutorial: false, campaign: true, campus: true });
    let wait = |sim: &mut Sim, cash: f64| {
        for _ in 0..200_000 {
            let ready = sim.milestone_progress().unwrap().product.unwrap().ready;
            if ready && sim.state().company.cash >= cash {
                return;
            }
            sim.step();
        }
        panic!("the company never had {cash}");
    };
    assert!(act(&mut sim, buy("mentoring")).is_empty());
    for a in garage_line_actions(&GarageLineOptions::default()) {
        assert_eq!(act(&mut sim, a), Vec::<String>::new());
    }
    wait(&mut sim, MILESTONES[0].price);
    assert!(act(&mut sim, ActionKind::Pitch).is_empty());
    // the AI lab goes in the hall, and its features through the gate
    let line = seed_addition_actions();
    let cost: f64 = line
        .iter()
        .map(|a| match &a.kind {
            ActionKind::Place { ty, .. } => price_of(*ty, 0),
            _ => 0.0,
        })
        .sum();
    let hall = upgrade_def("office-hall").unwrap().price;
    for _ in 0..200_000 {
        if sim.state().company.cash >= cost + hall {
            break;
        }
        sim.step();
    }
    assert!(!act(&mut sim, trash(24, 4)).is_empty());
    assert!(act(&mut sim, buy("office-hall")).is_empty());
    for a in line {
        assert_eq!(act(&mut sim, a), Vec::<String>::new());
    }
    wait(&mut sim, MILESTONES[1].price);
    assert!(act(&mut sim, ActionKind::Pitch).is_empty());
    assert_eq!(sim.state().milestones_reached, [1, 2]);
    println!("Series A closed after {} minutes", sim.state().tick / 1200);
}
