//! Buildings with several recipes: what each building can make, choosing one, and what choosing does.

use autonation_sim::config::{BUILDINGS, Opens, SPRINTS, building, is_taught};
use autonation_sim::entities::{accepts_kind, cycle_ticks, work};
use autonation_sim::inspect::{machine_io, recipes_of_type, recipes_view};
use autonation_sim::rates::max_rates;
use autonation_sim::recipes::{open_recipes, recipe_of};
use autonation_sim::sprints::{finish_sprints, newest_recipes};
use autonation_sim::{Action, ActionKind, CreateOptions, Entity, Item, ItemKind, Layer, MachineType, Sim};

fn sandbox() -> Sim {
    Sim::create(1, CreateOptions::default())
}

fn put(sim: &mut Sim, ty: MachineType) -> u32 {
    sim.queue(Action::place(ty, 10, 10, 1));
    sim.apply_pending();
    sim.entity_at(10, 10, Layer::Building).expect("built").id()
}

fn choose(sim: &mut Sim, recipe: &str) -> Vec<String> {
    sim.queue(ActionKind::SetRecipe { x: 10, y: 10, recipe: recipe.into() });
    sim.apply_pending().into_iter().map(|e| e.text).collect()
}

fn chosen(sim: &mut Sim, id: u32) -> &'static str {
    recipe_of(sim.state().machine(id).unwrap()).unwrap().id
}

#[test]
fn a_building_keeps_its_shape_whatever_it_makes() {
    let with: Vec<_> = BUILDINGS.iter().filter(|b| !b.recipes.is_empty()).collect();
    assert!(with.len() >= 3);
    for b in with {
        for (i, r) in b.recipes.iter().enumerate() {
            assert_eq!((r.work.size, r.work.price, r.work.name), (b.size, b.price, b.name), "{}", r.id);
            assert!(r.work.recipes.is_empty() && !r.work.summary.is_empty());
            assert_eq!(r.work.ports, b.ports, "{}", r.id);
            assert_eq!(b.recipes.iter().position(|o| o.id == r.id), Some(i), "{} is there once", r.id);
        }
        // a new one is set to its first recipe, which opens with the building
        assert_eq!(b.recipes[0].work.requires_milestone, b.requires_milestone);
        assert_eq!(b.recipes[0].work.output, b.output);
    }
}

#[test]
fn choosing_a_recipe_changes_what_it_takes_makes_and_needs() {
    let mut sim = sandbox();
    let id = put(&mut sim, MachineType::ProductStudio);
    assert_eq!(chosen(&mut sim, id), "feature");
    assert!(choose(&mut sim, "app").is_empty());
    let m = sim.state().machine(id).unwrap().clone();
    assert!(accepts_kind(work(&m), ItemKind::Integration) && !accepts_kind(work(&m), ItemKind::Code));
    assert!(cycle_ticks(&m, None) > building(MachineType::ProductStudio).cycle_ticks);
    let io = machine_io(sim.world(), id).unwrap();
    assert!(io.makes[0].text.to_lowercase().contains("app"), "{:?}", io.makes);
    let rates = max_rates(&Entity::Machine(m), None).unwrap();
    assert!(rates.out.contains_key("app") && !rates.out.contains_key("feature"), "{rates:?}");
    let view = recipes_view(sim.world(), id).unwrap();
    assert_eq!(view.iter().filter(|r| r.chosen).map(|r| r.id).collect::<Vec<_>>(), ["app"]);
    // it survives a save, and the first one is not even written down
    let mut loaded = Sim::deserialize(&sim.serialize()).unwrap();
    assert_eq!(chosen(&mut loaded, id), "app");
    choose(&mut sim, "feature");
    assert!(!sim.serialize().contains("\"recipe\""));
}

#[test]
fn changing_the_recipe_empties_the_building_and_can_be_undone() {
    let mut sim = sandbox();
    let id = put(&mut sim, MachineType::ProductStudio);
    let m = sim.state_mut().machine_mut(id).unwrap();
    m.input = (0..3).map(|i| Item::new(900 + i, ItemKind::Code)).collect();
    m.jammed = true;
    // the one it is set to already: nothing happens
    choose(&mut sim, "feature");
    assert_eq!(sim.state().machine(id).unwrap().input.len(), 3);
    choose(&mut sim, "integration");
    let m = sim.state().machine(id).unwrap();
    assert!(m.input.is_empty() && !m.jammed && !m.running);
    sim.queue(ActionKind::Undo);
    sim.apply_pending();
    assert_eq!(chosen(&mut sim, id), "feature");
}

#[test]
fn a_recipe_opens_with_its_round() {
    let mut sim = Sim::create(1, CreateOptions { tutorial: false, campaign: true, campus: false });
    let id = put(&mut sim, MachineType::ProductStudio);
    let said = choose(&mut sim, "app");
    assert!(said[0].contains("Series A"), "{said:?}");
    assert_eq!(chosen(&mut sim, id), "feature");
    let locked = |sim: &mut Sim| recipes_of_type(sim.world(), MachineType::ProductStudio).iter().filter(|r| r.locked.is_some()).count();
    assert_eq!(locked(&mut sim), 3);
    sim.state_mut().milestones_reached = vec![1, 2];
    assert_eq!(locked(&mut sim), 3, "a sprint of the round opens them");
    finish_sprints(sim.state_mut());
    assert_eq!(locked(&mut sim), 1);
    assert_eq!(open_recipes(sim.state(), MachineType::ProductStudio).count(), 3);
    choose(&mut sim, "app");
    assert_eq!(chosen(&mut sim, id), "app");
}

#[test]
fn a_sprint_opens_every_recipe_that_no_client_teaches() {
    // interfaces announce what a sprint opens (`newest_recipes`), and hide the rest until then
    for ty in MachineType::ALL {
        for r in building(ty).recipes.iter().skip(1).filter(|r| !is_taught(ty, r.id)) {
            assert!(SPRINTS.iter().any(|s| s.opens.contains(&Opens::Recipe(ty, r.id))), "{ty:?} {}", r.id);
        }
    }
    let mut sim = Sim::create(1, CreateOptions { tutorial: false, campaign: true, campus: false });
    assert!(newest_recipes(sim.state()).is_none());
    sim.state_mut().milestones_reached = vec![1, 2, 3];
    let (sprint, all) = newest_recipes(sim.state()).unwrap();
    assert_eq!((sprint.id, all.iter().map(|r| r.1.id).collect::<Vec<_>>()), ("something-bigger", vec!["integration", "app"]));
}

#[test]
fn a_building_with_one_job_says_so() {
    let mut sim = sandbox();
    let id = put(&mut sim, MachineType::WhiteboardRoom);
    assert!(choose(&mut sim, "app")[0].contains("one thing only"));
    assert!(recipes_view(sim.world(), id).is_none());
    let mut sim = sandbox();
    put(&mut sim, MachineType::AiLab);
    assert!(choose(&mut sim, "app")[0].contains("no such recipe"));
}
