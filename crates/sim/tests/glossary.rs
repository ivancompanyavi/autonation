//! The glossary: what is in it and when, where each thing is made and who needs it.

use autonation_sim::config::{BUILDINGS, NAMED_CLIENTS, THINGS, Thing};
use autonation_sim::glossary::{ThingView, UseView, glossary};
use autonation_sim::sprints::finish_sprints;
use autonation_sim::{ActionKind, CreateOptions, ItemKind, MachineType, Sim};

fn campaign(rounds: u32) -> Sim {
    let mut sim = Sim::create(1, CreateOptions { tutorial: false, campaign: true, campus: false });
    sim.state_mut().milestones_reached = (1..=rounds).collect();
    finish_sprints(sim.state_mut());
    sim
}

fn sandbox() -> Sim {
    Sim::create(1, CreateOptions::default())
}

fn all(sim: &mut Sim) -> Vec<ThingView> {
    glossary(sim.world())
}

fn find(sim: &mut Sim, t: Thing) -> ThingView {
    all(sim).into_iter().find(|v| v.thing == t).unwrap_or_else(|| panic!("{t:?} is not in it"))
}

fn who(uses: &[UseView]) -> Vec<(MachineType, Option<&'static str>)> {
    uses.iter().map(|u| (u.building, u.recipe)).collect()
}

#[test]
fn every_thing_has_one_text_that_names_no_building() {
    let kinds = ItemKind::ALL.into_iter().chain(ItemKind::PAPERS).map(Thing::Item);
    for t in kinds.chain([Thing::Power, Thing::Compute, Thing::Points]) {
        assert_eq!(THINGS.iter().filter(|d| d.thing == t).count(), 1, "{t:?}");
    }
    for d in THINGS {
        assert!(d.text.len() > 40, "{:?}", d.thing);
        // names change, and where things are made is read off the table
        for b in BUILDINGS.iter().filter(|b| b.name.contains(' ')) {
            assert!(!d.text.to_lowercase().contains(&b.name.to_lowercase()), "{:?} names the {}", d.thing, b.name);
        }
    }
}

#[test]
fn a_sandbox_can_make_all_of_it_and_everything_has_a_use() {
    let mut sim = sandbox();
    let v = all(&mut sim);
    let papers = THINGS.iter().filter(|d| matches!(d.thing, Thing::Item(k) if ItemKind::PAPERS.contains(&k))).count();
    assert_eq!(v.len(), THINGS.len() - papers, "the papers of a shop come with its job");
    for t in &v {
        assert!(t.made_in.iter().chain(&t.needed_by).all(|u| u.locked.is_none()), "{t:?}");
        // points are spent in Research, and a company is sold where it is made
        let ends = t.thing == Thing::Points || t.made_in.iter().all(|u| u.sells);
        assert_eq!(t.needed_by.is_empty(), ends, "{t:?}");
    }
}

#[test]
fn it_says_where_a_thing_is_made_and_who_needs_it() {
    let mut sim = sandbox();
    let code = find(&mut sim, Thing::Item(ItemKind::Code));
    let made = who(&code.made_in);
    assert!([MachineType::Office, MachineType::Coder].iter().all(|ty| made.iter().any(|m| m.0 == *ty)), "{made:?}");
    assert!(made.iter().all(|m| m.0 != MachineType::SeniorDesk), "whoever reads code doesn't make it");
    let reads = code.needed_by.iter().find(|u| u.building == MachineType::SeniorDesk).expect("reviews need code");
    assert!(reads.checks && reads.amount.is_some());
    assert!(who(&code.needed_by).contains(&(MachineType::ProductStudio, Some("Feature"))), "{:?}", code.needed_by);

    // an office makes 2 code blocks out of a story in 9 seconds
    let office = code.made_in.iter().find(|u| u.building == MachineType::Office).unwrap();
    assert!((office.amount.unwrap() - 2.0 * 60.0 / 9.0).abs() < 0.01, "{office:?}");
    assert_eq!(office.others, vec![vec![Thing::Item(ItemKind::DesignedStory), Thing::Item(ItemKind::PlannedStory)]]);

    let request = find(&mut sim, Thing::Item(ItemKind::Request));
    assert!(who(&request.made_in).contains(&(MachineType::Reception, None)));
    assert!(request.needed_by.iter().any(|u| u.building == MachineType::ProductOwner && u.others == vec![vec![Thing::Item(ItemKind::Story)]]));

    let app = find(&mut sim, Thing::Item(ItemKind::App));
    assert_eq!(app.worth, Some(12.0));
    assert!(app.needed_by.iter().any(|u| u.building == MachineType::ShipIt && u.sells));

    let compute = find(&mut sim, Thing::Compute);
    assert!(compute.made_in.iter().any(|u| u.building == MachineType::Server && u.others == vec![vec![Thing::Power]]));
    assert!(compute.needed_by.iter().any(|u| u.building == MachineType::Coder && u.amount.is_some()));
}

#[test]
fn a_story_counts_as_a_story_and_not_as_the_data_it_replaces() {
    let mut sim = sandbox();
    let amount = |v: ThingView| v.needed_by.iter().find(|u| u.building == MachineType::Coder).unwrap().amount.unwrap();
    let data = amount(find(&mut sim, Thing::Item(ItemKind::Data)));
    let story = amount(find(&mut sim, Thing::Item(ItemKind::DesignedStory)));
    assert!(story < data / 2.0, "{story} stories, {data} data");
}

#[test]
fn it_grows_with_the_company() {
    let sizes: Vec<usize> = (0..=5).map(|rounds| all(&mut campaign(rounds)).len()).collect();
    assert!(sizes.windows(2).all(|w| w[0] <= w[1]) && sizes[0] < sizes[1] && sizes[1] < sizes[2], "{sizes:?}");
    // in a new company there is no power, and what comes later is there only as a use of what one has
    let mut sim = campaign(0);
    assert!(all(&mut sim).iter().all(|v| ![Thing::Power, Thing::Item(ItemKind::App)].contains(&v.thing)));
    for v in all(&mut sim) {
        assert!(v.made_in[0].locked.is_none());
        let shut: Vec<bool> = v.needed_by.iter().map(|u| u.locked.is_some()).collect();
        assert!(shut.is_sorted(), "what is open comes first: {v:?}");
    }
}

#[test]
fn onboarding_shows_only_what_it_has_opened() {
    let mut sim = Sim::create(1, CreateOptions { tutorial: true, campaign: true, campus: true });
    let first = all(&mut sim).len();
    assert!(first > 0, "there is always something to read");
    // the building opens in the onboarding, this recipe of it only at Series A
    let code = find(&mut sim, Thing::Item(ItemKind::Code));
    let how = |recipe| code.needed_by.iter().find(|u| u.recipe == Some(recipe)).unwrap().locked.clone().unwrap();
    assert!(how("Feature").contains("onboarding") && how("Integration").contains("Series A"), "{:?}", code.needed_by);
    sim.queue(ActionKind::SkipTutorial);
    sim.apply_pending();
    assert!(all(&mut sim).len() >= first);
}

#[test]
fn a_recipe_of_a_client_is_in_it_once_learned() {
    let mut sim = campaign(5);
    let count = |sim: &mut Sim| all(sim).iter().map(|v| v.made_in.len()).sum::<usize>();
    let before = count(&mut sim);
    let c = NAMED_CLIENTS.iter().find(|c| c.recipes.iter().any(|r| r.1 == "leanFeature")).expect("somebody teaches it");
    sim.queue(ActionKind::TakeOrder { client: c.id.into() });
    sim.apply_pending();
    sim.state_mut().orders.iter_mut().find(|o| o.client == c.id).unwrap().done = true;
    sim.queue(ActionKind::LearnRecipe { client: c.id.into(), recipe: "leanFeature".into() });
    sim.apply_pending();
    assert_eq!(count(&mut sim), before + 1);
    let feature = find(&mut sim, Thing::Item(ItemKind::Feature));
    assert!(who(&feature.made_in).contains(&(MachineType::ProductStudio, Some("Lean feature"))));
}
