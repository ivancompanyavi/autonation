//! The views behind the build hologram, dismantling and the machine panel agree with the rules.

use autonation_sim::config::building;
use autonation_sim::inspect::{
    cycle_progress, dismantle_view, placement_view, stock_view, unlock_hint,
};
use autonation_sim::scenarios::{GarageLineOptions, garage_line, series_a_line};
use autonation_sim::{ActionKind, CreateOptions, EntityType, LineType, MachineType, Sim};

fn campaign() -> Sim {
    let mut sim = Sim::create(
        1,
        CreateOptions {
            tutorial: false,
            campaign: true,
            campus: false,
        },
    );
    sim.state_mut().company.cash = 1_000_000.0;
    sim
}

fn place(sim: &mut Sim, ty: EntityType, x: i32, y: i32) {
    sim.queue(ActionKind::Place {
        ty,
        x,
        y,
        dir: Some(1),
        model: None,
        tier: None,
    });
    sim.apply_pending();
}

#[test]
fn placement_agrees_with_can_place_everywhere() {
    let mut sim = series_a_line(42);
    let (w, h) = (sim.state().width, sim.state().height);
    for ty in [
        EntityType::Machine(MachineType::ProductStudio),
        EntityType::Machine(MachineType::Trash),
        EntityType::Belt,
        EntityType::Line(LineType::PowerLine),
    ] {
        for y in -1..=h {
            for x in -1..=w {
                let ok = sim.can_place(ty, x, y).is_ok();
                let v = placement_view(sim.world(), ty, x, y, 0);
                assert_eq!(v.problems.is_empty(), ok, "{ty:?} at {x},{y}: {v:?}");
                assert_eq!(v.cells.iter().all(|c| c.free), ok, "{ty:?} at {x},{y}");
            }
        }
    }
}

#[test]
fn placement_names_what_is_in_the_way_and_what_is_missing() {
    let mut sim = campaign();
    let uni = EntityType::Machine(MachineType::University);
    place(&mut sim, uni, 10, 10);
    let size = building(MachineType::University).size;
    // overlap only the last column
    let v = placement_view(sim.world(), uni, 10 + size - 1, 10, 0);
    assert_eq!(v.problems, ["In the way: University"]);
    assert!(v.cells.iter().any(|c| c.free) && v.cells.iter().any(|c| !c.free));
    let v = placement_view(sim.world(), uni, -1, 0, 0);
    assert_eq!(v.problems, ["Outside the map"]);
    sim.state_mut().company.cash = 5.0;
    let v = placement_view(sim.world(), uni, 20, 20, 0);
    assert_eq!(v.problems.len(), 1);
    assert!(v.problems[0].starts_with("Not enough cash: it costs $") && v.problems[0].ends_with("you have $5"));
}

#[test]
fn locked_buildings_say_how_they_open() {
    let mut sim = campaign();
    let hint = |sim: &mut Sim, m: MachineType| unlock_hint(sim.world(), EntityType::Machine(m));
    assert_eq!(hint(&mut sim, MachineType::Office), None);
    assert_eq!(
        hint(&mut sim, MachineType::Generator).as_deref(),
        Some("Opens when you close the Seed round")
    );
    let mut new = Sim::create(
        1,
        CreateOptions {
            tutorial: true,
            campaign: true,
            campus: false,
        },
    );
    assert_eq!(
        hint(&mut new, MachineType::ProductStudio).as_deref(),
        Some("Opens at onboarding step 2")
    );
    // every type is either buildable or says how it opens
    for ty in autonation_sim::tutorial::all_types() {
        let open = new.buildable_types().contains(&ty);
        assert_eq!(unlock_hint(new.world(), ty).is_none(), open, "{ty:?}");
    }
}

#[test]
fn dismantling_pays_back_what_the_view_says() {
    let mut sim = campaign();
    place(&mut sim, EntityType::Machine(MachineType::University), 10, 10);
    sim.run(2000); // nothing takes the juniors, so they pile up inside
    let id = *sim.state().entities.keys().next().unwrap();
    let v = dismantle_view(sim.world(), id).unwrap();
    assert_eq!(v.name, "University");
    assert!(v.items_lost > 0);
    let cash = sim.state().company.cash;
    sim.queue(ActionKind::Remove {
        x: 10,
        y: 10,
        layer: None,
    });
    sim.apply_pending();
    assert_eq!(sim.state().company.cash - cash, v.refund.unwrap());
    assert!(v.refund.unwrap() > 0.0);

    let mut sandbox = Sim::create(1, CreateOptions::default());
    place(&mut sandbox, EntityType::Belt, 3, 3);
    let id = *sandbox.state().entities.keys().next().unwrap();
    assert_eq!(dismantle_view(sandbox.world(), id).unwrap().refund, None);
}

#[test]
fn progress_and_stock_stay_in_range_and_move() {
    for mut sim in [
        series_a_line(42),
        garage_line(&GarageLineOptions::default()),
    ] {
        let ids: Vec<u32> = sim
            .state()
            .entities
            .values()
            .filter_map(|e| e.as_machine().map(|m| m.id))
            .collect();
        let mut moved = false;
        for _ in 0..200 {
            let before: Vec<_> = ids.iter().map(|&id| cycle_progress(sim.world(), id)).collect();
            sim.run(7);
            for (&id, was) in ids.iter().zip(before) {
                let now = cycle_progress(sim.world(), id);
                assert!(now.is_none_or(|p| (0.0..=1.0).contains(&p)));
                moved |= now > was;
                let s = stock_view(sim.world(), id).unwrap();
                for l in s.inputs.iter().chain(&s.outputs) {
                    assert!(!l.name.is_empty() && l.capacity > 0.0, "{l:?}");
                    assert_eq!(l.kind.is_none(), l.name == "Developers", "{l:?}");
                }
            }
        }
        assert!(moved);
    }
}
