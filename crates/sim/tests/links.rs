//! Links: the buildings that join floors and buildings of the campus, one end in each.

use autonation_sim::config::{AREAS, LEVEL_ROWS, LinkRoute, MILESTONES, ROUTES, building, tiers_of};
use autonation_sim::inspect::{dismantle_view, link_view, machine_status, placement_view, research_view};
use autonation_sim::links::{interval, link_of, partner};
use autonation_sim::sprints::finish_sprints;
use autonation_sim::types::RemoveLayer;
use autonation_sim::{Action, ActionKind, CreateOptions, EntityType, EventLevel, Layer, LineType, MachineType as M, Sim};

/// The hall's first column, and the row right above a hall row.
const X: i32 = 23;
const UP: i32 = LEVEL_ROWS;

fn sandbox() -> Sim {
    Sim::create(1, CreateOptions { campus: true, ..CreateOptions::default() })
}

fn campaign(areas: &[&str], rounds: u32) -> Sim {
    let mut sim = Sim::create(1, CreateOptions { campus: true, campaign: true, tutorial: false });
    sim.state_mut().company.cash = 1e8;
    sim.state_mut().milestones_reached = (1..=rounds).collect();
    finish_sprints(sim.state_mut());
    sim.state_mut().upgrades = areas.iter().map(|a| a.to_string()).collect();
    // these tests build with trashes, which a study opens
    sim.state_mut().upgrades.push("spring-cleaning".into());
    sim
}

/// Queue and apply; the warnings it caused.
fn act(sim: &mut Sim, actions: Vec<Action>) -> Vec<String> {
    for a in actions {
        sim.queue(a);
    }
    sim.apply_pending().into_iter().filter(|e| e.level == EventLevel::Warn).map(|e| e.text).collect()
}

fn build(sim: &mut Sim, actions: Vec<Action>) {
    assert_eq!(act(sim, actions), Vec::<String>::new());
}

fn at(sim: &mut Sim, x: i32, y: i32) -> Option<u32> {
    sim.entity_at(x, y, Layer::Building).map(|e| e.id())
}

fn place(ty: impl Into<EntityType>, x: i32, y: i32, dir: u8) -> Action {
    Action::place(ty, x, y, dir)
}

fn tiered(ty: M, x: i32, y: i32, tier: i64) -> Action {
    Action::new(ActionKind::Place { ty: ty.into(), x, y, dir: Some(1), model: None, tier: Some(tier) })
}

fn wire(kind: LineType, (x0, y0): (i32, i32), (x1, y1): (i32, i32)) -> Vec<Action> {
    (y0..=y1).flat_map(|y| (x0..=x1).map(move |x| place(EntityType::Line(kind), x, y, 1))).collect()
}

#[test]
fn the_tables_agree() {
    for ty in M::ALL {
        let Some(l) = &building(ty).link else { continue };
        let other = building(l.other).link.as_ref().unwrap();
        assert_eq!((other.other, other.carries, other.routes), (ty, l.carries, l.routes), "{ty:?}");
        assert!(l.routes.iter().all(|r| ROUTES.iter().any(|d| d.route == *r)));
        // a link is the lowest-capacity segment at every tier, and opens with the belt or line it joins
        let around = tiers_of(l.carries);
        assert_eq!(l.tiers.len(), around.len());
        for (mine, theirs) in l.tiers.iter().zip(around) {
            assert!(mine.capacity < theirs.capacity, "{}", mine.name);
            if mine.travel_ticks > 0 {
                assert_eq!(mine.travel_ticks % interval(mine), 0, "{}", mine.name);
            }
        }
    }
    // bridges and trunk lines carry less than lifts and risers
    let first = |ty: M| building(ty).link.unwrap().tiers[0].capacity;
    assert!(first(M::BeltBridge) < first(M::BeltLift));
    assert!(first(M::PowerTrunk) < first(M::PowerRiser));
    assert!(first(M::ComputeTrunk) < first(M::ComputeRiser));
}

#[test]
fn both_ends_find_each_other() {
    let mut pairs = 0;
    for ty in M::ALL.into_iter().filter(|t| link_of((*t).into()).is_some()) {
        for a in AREAS {
            for y in a.row()..a.row() + a.height {
                for x in a.x..a.x + a.width {
                    let Ok(p) = partner(ty, x, y) else { continue };
                    let back = partner(building(ty).link.unwrap().other, p.x, p.y).unwrap();
                    assert_eq!((back.x, back.y, back.route), (x, y, p.route), "{ty:?} at {x},{y}");
                    assert_eq!(back.dir, p.dir.map(|d| (d + 2) % 4));
                    pairs += 1;
                }
            }
        }
    }
    assert!(pairs > 1000);
    let lift = partner(M::BeltLift, 30, 5).unwrap();
    assert_eq!((lift.x, lift.y, lift.route), (30, 5 + UP, LinkRoute::Floors));
    let bridge = partner(M::BeltBridge, 54, UP + 3).unwrap();
    assert_eq!((bridge.x, bridge.y, bridge.dir), (64, UP + 3, Some(1)));
    let trunk = partner(M::ComputeTrunk, 40, 40).unwrap();
    assert_eq!((trunk.x, trunk.y, trunk.dir), (40, 19, Some(0)));
    // not at the wall, not for belts, not where people walk, not in the Garage
    assert!(partner(M::BeltBridge, 53, UP + 3).is_err());
    assert!(partner(M::BeltBridge, 40, 19).is_err());
    assert!(partner(M::PowerTrunk, 54, UP + 9).unwrap_err().contains("walkway"));
    assert!(partner(M::BeltLift, 5, 5).is_err());
}

#[test]
fn a_click_places_both_ends_and_one_removal_takes_both() {
    let mut sim = campaign(&["office-hall", "second-floor"], 2);
    let price = building(M::BeltLift).price;
    let cash = sim.state().company.cash;
    build(&mut sim, vec![place(M::BeltLift, X, 5, 1)]);
    assert_eq!(sim.state().company.cash, cash - price);
    let (a, b) = (at(&mut sim, X, 5).unwrap(), at(&mut sim, X, 5 + UP).unwrap());
    let ends = |sim: &Sim| [a, b].map(|id| sim.state().machine(id).map(|m| (m.ty, m.peer, m.dir)));
    assert_eq!(ends(&sim), [Some((M::BeltLift, Some(b), 1)), Some((M::BeltLiftExit, Some(a), 1))]);
    let v = dismantle_view(sim.world(), b).unwrap();
    assert_eq!(v.refund, Some(price), "either end shows what the pair cost");

    // each end of a lift turns by itself
    build(&mut sim, vec![Action::new(ActionKind::Rotate { x: X, y: 5 + UP })]);
    assert_eq!(ends(&sim).map(|m| m.unwrap().2), [1, 2]);

    // both go when the far end is removed, and undo brings both back
    build(&mut sim, vec![Action::new(ActionKind::Remove { x: X, y: 5 + UP, layer: Some(RemoveLayer::Building) })]);
    assert_eq!(ends(&sim), [None, None]);
    assert_eq!(sim.state().company.cash, cash);
    build(&mut sim, vec![Action::new(ActionKind::Undo)]);
    assert_eq!(ends(&sim).map(|m| m.unwrap().1), [Some(b), Some(a)]);
    for _ in 0..2 {
        build(&mut sim, vec![Action::new(ActionKind::Undo)]);
    }
    assert!(sim.state().entities.is_empty());
    assert_eq!(sim.state().company.cash, cash);
}

#[test]
fn a_link_needs_room_and_an_owned_area_at_both_ends() {
    let mut sim = campaign(&["office-hall"], 1);
    let warned = act(&mut sim, vec![place(M::BeltLift, X, 5, 1)]);
    assert_eq!(warned, ["Locked: it is not open yet."]);
    let view = placement_view(sim.world(), M::BeltLift.into(), X, 5, 0);
    assert!(view.problems[0].contains("Series A"), "{view:?}");

    let mut sim = campaign(&["office-hall", "second-floor", "annex"], 4);
    build(&mut sim, vec![place(M::Trash, X, 5 + UP, 0)]);
    let view = placement_view(sim.world(), M::BeltLift.into(), X, 5, 0);
    assert_eq!(view.problems, ["The other end has no room", "In the way: Trash"]);
    assert_eq!(view.cells.iter().map(|c| (c.x, c.y, c.free)).collect::<Vec<_>>(), [(X, 5, true), (X, 5 + UP, false)]);
    assert_eq!(act(&mut sim, vec![place(M::BeltLift, X, 5, 1)]), ["The other end has no room: that space is taken"]);
    // the data center is not bought yet
    let warned = act(&mut sim, vec![place(M::PowerTrunk, 40, 19, 1)]);
    assert!(warned[0].contains("own yet"), "{warned:?}");
    // only in the hall and the second floor, only at the wall
    let warned = act(&mut sim, vec![place(M::BeltLift, 3, 3, 1), place(M::BeltBridge, 40, UP + 4, 1)]);
    assert!(warned[0].starts_with("A lift needs a floor") && warned[1].starts_with("A bridge starts at the wall"), "{warned:?}");
    assert_eq!(sim.state().entities.len(), 1);
    // an open map has no links
    let flat = Sim::create(1, CreateOptions::default());
    assert!(!flat.buildable_types().iter().any(|t| link_of(*t).is_some()));
}

/// Coal on a belt into the entrance at (x, y) facing east, and a belt away from its exit into a trash.
fn haul(sim: &mut Sim, link: Action, (x, y): (i32, i32), (ox, oy): (i32, i32)) {
    build(
        sim,
        vec![
            place(M::CoalMine, x - 4, y, 1),
            place(M::CoalMine, x - 4, y + 2, 1),
            place(EntityType::Belt, x - 2, y, 1),
            place(EntityType::Belt, x - 2, y + 1, 0),
            place(EntityType::Belt, x - 2, y + 2, 0),
            place(EntityType::Belt, x - 1, y, 1),
            link,
            place(EntityType::Belt, ox + 1, oy, 1),
            place(M::Trash, ox + 2, oy, 1),
        ],
    );
}

fn trashed(sim: &mut Sim, ticks: u32) -> u64 {
    let before = sim.state().stats.trashed;
    sim.run(ticks);
    sim.state().stats.trashed - before
}

#[test]
fn belt_links_carry_their_rate_and_no_more() {
    // (link, entrance, exit), and the sample line's supply is above every rate tested here
    for (ty, from, to) in [(M::BeltLift, (X + 4, 5), (X + 4, 5 + UP)), (M::BeltBridge, (54, UP + 3), (64, UP + 3))] {
        let mut sim = sandbox();
        haul(&mut sim, tiered(ty, from.0, from.1, 0), from, to);
        sim.run(400);
        let tier = building(ty).link.unwrap().tiers[0];
        let supply = sim.state().stats.produced_of(autonation_sim::ItemKind::Coal) as f64 / 20.0;
        let want = (tier.capacity * 100.0).min(supply * 100.0);
        let got = trashed(&mut sim, 2000) as f64;
        assert!((got - want).abs() <= want * 0.05 + 1.0, "{ty:?}: {got} in 100 s, want {want}");
    }
}

#[test]
fn a_full_exit_stops_the_line_and_the_panel_says_so() {
    let mut sim = sandbox();
    haul(&mut sim, tiered(M::BeltBridge, 54, UP + 3, 0), (54, UP + 3), (64, UP + 3));
    build(&mut sim, vec![Action::new(ActionKind::Remove { x: 65, y: UP + 3, layer: None })]);
    sim.run(3000);
    let id = at(&mut sim, 54, UP + 3).unwrap();
    let t = building(M::BeltBridge).link.unwrap().tiers[0];
    let held = sim.state().machine(id).unwrap().carrying.clone().unwrap();
    assert_eq!(held.len() as u32, t.travel_ticks / interval(&t) + 1, "they queue up on the bridge");
    assert!(machine_status(sim.world(), id).unwrap().message.contains("other end"));
    assert_eq!(dismantle_view(sim.world(), id).unwrap().items_lost, held.len() + 1);
    // saved in mid-air, they still arrive
    let mut again = Sim::deserialize(&sim.serialize()).unwrap();
    assert_eq!(again.state(), sim.state());
    build(&mut again, vec![place(EntityType::Belt, 65, UP + 3, 1)]);
    assert!(trashed(&mut again, 400) >= held.len() as u64);
}

/// A powered server in the hall and nothing else; its compute line is at (X + 8, 5).
fn power_plant(sim: &mut Sim) {
    build(
        sim,
        vec![place(M::CoalMine, X, 2, 1), place(EntityType::Belt, X + 2, 2, 1), place(M::Generator, X + 3, 2, 1), place(M::Server, X + 6, 2, 1)],
    );
    build(sim, wire(LineType::PowerLine, (X + 5, 2), (X + 5, 4)));
    build(sim, wire(LineType::PowerLine, (X + 6, 4), (X + 6, 4)));
}

#[test]
fn a_riser_joins_two_floors_into_one_network() {
    let mut sim = sandbox();
    power_plant(&mut sim);
    build(&mut sim, vec![place(M::PowerRiser, X + 5, 5, 1)]);
    build(&mut sim, vec![place(M::Coder, X + 7, 8 + UP, 1)]);
    // the riser alone reaches nothing upstairs
    let coder = at(&mut sim, X + 7, 8 + UP).unwrap();
    let riser = at(&mut sim, X + 5, 5 + UP).unwrap();
    sim.run(100);
    assert_eq!(sim.world().ratio_of(coder, LineType::PowerLine), None);
    let v = link_view(sim.world(), riser).unwrap();
    assert_eq!((v.connected, v.other_connected, v.other_area), (false, true, "Office hall"));
    assert!(machine_status(sim.world(), riser).unwrap().message.contains("this end"));
    let whole = sim.world().networks(LineType::PowerLine)[0].capacity;
    assert_eq!(whole, tiers_of(autonation_sim::config::ConnectionType::PowerLine)[0].capacity, "an idle riser limits nothing");

    build(&mut sim, wire(LineType::PowerLine, (X + 5, 6 + UP), (X + 5, 7 + UP)));
    build(&mut sim, wire(LineType::PowerLine, (X + 6, 7 + UP), (X + 7, 7 + UP)));
    assert_eq!(sim.world().ratio_of(coder, LineType::PowerLine), Some(1.0));
    let nets = sim.world().networks(LineType::PowerLine);
    assert_eq!(nets.len(), 1);
    assert_eq!(nets[0].capacity, building(M::PowerRiser).link.unwrap().tiers[0].capacity);
    // cut it, and upstairs goes dark
    build(&mut sim, vec![Action::new(ActionKind::Remove { x: X + 5, y: 5, layer: Some(RemoveLayer::Building) })]);
    assert_eq!(sim.world().ratio_of(coder, LineType::PowerLine), Some(0.0));
}

#[test]
fn upgrading_raises_both_ends_with_the_lines_tier() {
    let mut sim = campaign(&["office-hall", "second-floor"], 2);
    build(&mut sim, vec![place(M::PowerRiser, X, 5, 1)]);
    let up = Action::new(ActionKind::Upgrade { x: X, y: 5 + UP });
    assert!(act(&mut sim, vec![up.clone()])[0].contains("opens with heavy power lines"));
    assert!(act(&mut sim, vec![tiered(M::PowerRiser, X + 1, 5, 1)])[0].starts_with("Heavy power riser is not open yet"));
    sim.state_mut().upgrades.push("heavy-power".into());
    let cash = sim.state().company.cash;
    build(&mut sim, vec![up]);
    let price = building(M::PowerRiser).price;
    let factor = building(M::PowerRiser).link.unwrap().tiers[1].price_factor;
    assert_eq!(cash - sim.state().company.cash, price * (factor - 1.0));
    let id = at(&mut sim, X, 5).unwrap();
    let other = at(&mut sim, X, 5 + UP).unwrap();
    assert!([id, other].iter().all(|i| sim.state().machine(*i).unwrap().tier == Some(1)));
    assert_eq!(dismantle_view(sim.world(), id).unwrap().refund, Some(price * factor));
    build(&mut sim, vec![Action::new(ActionKind::Undo)]);
    assert!([id, other].iter().all(|i| sim.state().machine(*i).unwrap().tier == Some(0)));
    assert_eq!(sim.state().company.cash, cash);
}

#[test]
fn a_link_moves_with_both_ends_and_only_where_they_still_face() {
    let mut sim = sandbox();
    build(&mut sim, vec![place(M::BeltBridge, 54, UP + 3, 1), place(M::BeltLift, X, 5, 1)]);
    let shift = |x: i32, y: i32, dx, dy| Action::new(ActionKind::Move { x0: x, y0: y, x1: x, y1: y, dx, dy, reconnect: None });
    build(&mut sim, vec![shift(54, UP + 3, 0, 2), shift(X, 5 + UP, 3, 1)]);
    for (x, y) in [(54, UP + 5), (64, UP + 5), (X + 3, 6), (X + 3, 6 + UP)] {
        assert!(at(&mut sim, x, y).is_some(), "{x},{y}");
    }
    assert!(!act(&mut sim, vec![shift(54, UP + 5, -1, 0)]).is_empty(), "away from the wall");
}

#[test]
fn servers_in_the_data_center_give_more_for_the_same_power() {
    let mut sim = sandbox();
    power_plant(&mut sim);
    // a second server across the yard, fed through a power trunk line
    build(&mut sim, wire(LineType::PowerLine, (X + 5, 5), (X + 5, 18)));
    build(&mut sim, vec![place(M::PowerTrunk, X + 5, 19, 1), place(M::Server, X + 6, 42, 1)]);
    build(&mut sim, wire(LineType::PowerLine, (X + 5, 41), (X + 5, 44)));
    build(&mut sim, wire(LineType::PowerLine, (X + 6, 44), (X + 6, 44)));
    build(&mut sim, wire(LineType::ComputeLine, (X + 7, 4), (X + 7, 4)));
    build(&mut sim, wire(LineType::ComputeLine, (X + 7, 44), (X + 7, 44)));
    sim.run(200);
    let supply = |sim: &mut Sim, y: i32| sim.world().compute_network_at(X + 7, y).unwrap().supply;
    let (hall, center) = (supply(&mut sim, 4), supply(&mut sim, 44));
    assert!(hall > 0.0);
    let factor = AREAS.iter().find(|a| a.id == "data-center").unwrap().compute_factor;
    assert!(factor > 1.0);
    assert_eq!(center, hall * factor);
}

#[test]
fn every_area_and_link_opens_in_its_round() {
    for m in MILESTONES {
        let mut sim = campaign(&[], m.index);
        let sold: Vec<_> = research_view(sim.world()).upgrades.iter().filter(|u| AREAS.iter().any(|a| a.id == u.id && u.status == autonation_sim::inspect::UpgradeStatus::Available)).map(|u| u.id).collect();
        assert_eq!(sold.len(), m.index as usize, "{}: {sold:?}", m.round);
    }
}
