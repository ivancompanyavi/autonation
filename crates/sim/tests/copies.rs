//! The copy machine: a line is taken from the map and laid again, turned or not.

use autonation_sim::config::building;
use autonation_sim::copies::{Copy, MAX_SIDE, copy_from, copy_view};
use autonation_sim::entities::size_of;
use autonation_sim::ports::ports_of;
use autonation_sim::recipes::{recipe_hint, recipe_of};
use autonation_sim::scenarios::{GarageLineOptions, garage_line_actions, junction_line_actions};
use autonation_sim::{Action, ActionKind, CreateOptions, Entity, MachineType, Sim};

fn played(actions: Vec<Action>) -> Sim {
    let mut sim = Sim::create(1, CreateOptions::default());
    for a in actions {
        sim.queue(a);
    }
    sim.apply_pending();
    sim
}

/// The corners of everything built.
fn corners(sim: &Sim) -> ((i32, i32), (i32, i32)) {
    let all = || sim.state().entities.values();
    let lo = (all().map(|e| e.x()).min().unwrap(), all().map(|e| e.y()).min().unwrap());
    let hi = (all().map(|e| e.x() + size_of(e.ty()) - 1).max().unwrap(), all().map(|e| e.y() + size_of(e.ty()) - 1).max().unwrap());
    (lo, hi)
}

fn lay(sim: &mut Sim, copy: &Copy, x: i32, y: i32) {
    for a in copy.actions(x, y) {
        sim.queue(Action::grouped(a, 7.0));
    }
    sim.apply_pending();
}

/// The Garage line in pieces that fit: its first `MAX_SIDE` columns.
fn part_of_the_line() -> (Sim, Copy) {
    let mut sim = played(garage_line_actions(&GarageLineOptions::default()));
    let (lo, hi) = corners(&sim);
    let far = (hi.0.min(lo.0 + MAX_SIDE - 1), hi.1.min(lo.1 + MAX_SIDE - 1));
    let copy = copy_from(sim.world(), lo, far).unwrap();
    (sim, copy)
}

#[test]
fn a_copy_laid_elsewhere_is_the_same_line() {
    let (_, copy) = part_of_the_line();
    assert!(copy.pieces.iter().any(|p| p.ty.machine().is_some()) && copy.pieces.iter().any(|p| p.tier.is_some()));
    let mut sim = played(vec![]);
    let v = copy_view(sim.world(), &copy, 5, 6);
    assert_eq!(v.problems, Vec::<String>::new());
    assert_eq!(v.price, None, "a sandbox is free");
    lay(&mut sim, &copy, 5, 6);
    assert_eq!(sim.state().entities.len(), copy.pieces.len());
    let again = copy_from(sim.world(), (5, 6), (4 + copy.width, 5 + copy.height)).unwrap();
    let sorted = |c: &Copy| {
        let mut all: Vec<String> = c.pieces.iter().map(|p| format!("{p:?}")).collect();
        all.sort();
        all
    };
    assert_eq!(sorted(&again), sorted(&copy));
}

#[test]
fn one_undo_takes_all_of_it_back() {
    let (mut sim, copy) = part_of_the_line();
    let before = sim.state().entities.len();
    let (_, hi) = corners(&sim);
    lay(&mut sim, &copy, 1, hi.1 + 2);
    assert_eq!(sim.state().entities.len(), before + copy.pieces.len());
    sim.queue(autonation_sim::ActionKind::Undo);
    sim.apply_pending();
    assert_eq!(sim.state().entities.len(), before);
}

#[test]
fn a_turned_copy_joins_up_like_the_first() {
    let (_, copy) = part_of_the_line();
    // every port that met a belt or line still meets one
    let met = |c: &Copy| {
        let on = |x: i32, y: i32| c.pieces.iter().filter(|p| p.tier.is_some() && (p.x, p.y) == (x, y)).count();
        let ports = c.pieces.iter().filter_map(|p| p.ty.machine().map(|m| ports_of(m, p.x, p.y, p.dir)));
        let mut all: Vec<String> = ports.flatten().map(|p| format!("{:?} {}", p.kind, on(p.ox, p.oy))).collect();
        all.sort();
        all
    };
    let mut c = copy.clone();
    for _ in 0..4 {
        c = c.turned();
        assert_eq!(met(&c), met(&copy));
        assert!(c.pieces.iter().all(|p| p.x >= 0 && p.y >= 0 && p.x + size_of(p.ty) <= c.width && p.y + size_of(p.ty) <= c.height));
    }
    assert_eq!(c, copy);
}

#[test]
fn how_a_building_is_set_up_is_copied() {
    let mut sim = played(junction_line_actions());
    let filters = |sim: &Sim| sim.state().entities.values().filter_map(|e| e.as_machine()).filter(|m| m.filter.is_some()).count();
    assert!(filters(&sim) > 0);
    let (x, y) = sim.state().entities.values().filter_map(|e| e.as_machine()).find(|m| m.filter.is_some()).map(|m| (m.x, m.y)).unwrap();
    let copy = copy_from(sim.world(), (x, y), (x, y)).unwrap();
    let mut other = played(vec![]);
    lay(&mut other, &copy, 3, 3);
    assert_eq!(filters(&other), 1);
}

/// Every building with recipes, set to each of them, copied into an empty map as one undo.
#[test]
fn what_a_building_is_set_to_make_is_copied() {
    for ty in MachineType::ALL {
        let b = building(ty);
        for r in b.recipes {
            let set = ActionKind::SetRecipe { x: 10, y: 10, recipe: r.id.into() };
            let mut sim = played(vec![Action::place(ty, 10, 10, 0), set.into()]);
            let end = 9 + b.size;
            let copy = copy_from(sim.world(), (10, 10), (end, end)).unwrap();
            let mut other = played(vec![]);
            assert_eq!(copy_view(other.world(), &copy, 3, 3).problems, Vec::<String>::new());
            lay(&mut other, &copy, 3, 3);
            let there = other.state().entities.values().find_map(|e| e.as_machine()).unwrap();
            assert_eq!(recipe_of(there).unwrap().id, r.id, "{}", b.name);
            other.queue(ActionKind::Undo);
            other.apply_pending();
            assert!(other.state().entities.is_empty(), "{} {}", b.name, r.id);
        }
    }
}

#[test]
fn a_recipe_that_is_not_open_yet_stops_a_copy() {
    let set = ActionKind::SetRecipe { x: 10, y: 10, recipe: "app".into() };
    let mut sim = played(vec![Action::place(MachineType::ProductStudio, 10, 10, 0), set.into()]);
    let copy = copy_from(sim.world(), (10, 10), (15, 15)).unwrap();
    let mut company = Sim::create(1, CreateOptions { campaign: true, ..CreateOptions::default() });
    let app = building(MachineType::ProductStudio).recipes.iter().find(|r| r.id == "app").unwrap();
    let hint = recipe_hint(company.state(), MachineType::ProductStudio, app).unwrap();
    assert!(copy_view(company.world(), &copy, 2, 2).problems.contains(&hint));
}

#[test]
fn it_says_why_it_cannot_be_laid_and_what_it_costs() {
    let (mut sim, copy) = part_of_the_line();
    let (lo, _) = corners(&sim);
    let v = copy_view(sim.world(), &copy, lo.0, lo.1);
    assert!(v.problems.iter().any(|p| p.starts_with("In the way: ")), "{:?}", v.problems);
    assert!(v.cells.iter().any(|c| !c.free));
    // in a company it is paid, all at once
    let mut company = Sim::create(1, CreateOptions { campaign: true, ..CreateOptions::default() });
    company.state_mut().company.cash = 1.0;
    let v = copy_view(company.world(), &copy, 2, 2);
    assert!(v.price.unwrap() > 1.0);
    assert!(v.problems.iter().any(|p| p.starts_with("Not enough cash")), "{:?}", v.problems);
}

#[test]
fn what_is_too_big_or_only_fits_in_one_place_stays_out() {
    let mut sim = played(vec![]);
    assert!(copy_from(sim.world(), (0, 0), (MAX_SIDE, 0)).unwrap_err().contains("Too big"));
    assert!(copy_from(sim.world(), (0, 0), (5, 5)).unwrap_err().contains("Nothing to copy"));
    let (sim, copy) = part_of_the_line();
    let linked = |e: &Entity| e.ty().machine().is_some_and(|m| building(m).link.is_some());
    assert!(!sim.state().entities.values().any(linked));
    assert!(copy.pieces.iter().all(|p| p.ty.machine().is_none_or(|m| building(m).link.is_none())));
}
