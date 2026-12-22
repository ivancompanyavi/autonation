//! The objectives of every round: they can be done when they are asked for, the sample factories meet them, and a
//! factory built another way is not held up. (`crates/client/tests/novice.rs` plays by them.)

use autonation_sim::cash::research_price;
use autonation_sim::config::{MILESTONES, OBJECTIVES, ObjectiveGoal, TUTORIAL, TutorialGoal, UPGRADES, building, upgrade_def};
use autonation_sim::objectives::{ObjectivesView, objectives_view};
use autonation_sim::scenarios::{
    GarageLineOptions, after_ipo_line_actions, campus_apps_actions, campus_company_actions, campus_platforms_actions, garage_line_actions, moved, seed_addition_actions,
};
use autonation_sim::tutorial::required_milestone;
use autonation_sim::{Action, CreateOptions, EntityType, ItemKind, LineType, MachineType, Sim};

fn goals(round: usize) -> Vec<ObjectiveGoal> {
    OBJECTIVES.iter().filter(|o| o.round == round).map(|o| o.goal).collect()
}

/// What an objective needs to be buildable.
fn types(goal: ObjectiveGoal) -> Vec<EntityType> {
    match goal {
        ObjectiveGoal::Stand { building, .. } | ObjectiveGoal::StandIn { building, .. } => vec![building.into()],
        ObjectiveGoal::Feed { to, .. } => vec![to.into()],
        ObjectiveGoal::Power { building } => vec![building.into(), LineType::PowerLine.into()],
        ObjectiveGoal::Compute { building } => vec![building.into(), LineType::ComputeLine.into()],
        _ => vec![],
    }
}

/// A campaign `closed` rounds in, with everything those rounds sell and the money for more.
fn campaign(closed: usize, actions: Vec<Action>) -> Sim {
    let mut sim = Sim::create(5, CreateOptions { tutorial: false, campaign: true, campus: true });
    let st = sim.state_mut();
    st.milestones_reached = MILESTONES.iter().take(closed).map(|m| m.index).collect();
    st.company.rounds_seen = closed;
    st.company.cash = 1e12;
    st.upgrades = UPGRADES.iter().filter(|u| u.requires_milestone as usize <= closed).map(|u| u.id.to_string()).collect();
    st.unlocked_models = ["1.0", "2.0", "3.0", "4.0"].iter().take(closed.max(2) - 1).map(|m| m.to_string()).collect();
    for a in actions {
        sim.queue(a);
    }
    let bad: Vec<_> = sim.apply_pending().into_iter().filter(|e| e.level == autonation_sim::EventLevel::Warn).collect();
    assert!(bad.is_empty(), "{bad:?}");
    sim
}

fn list(sim: &mut Sim) -> ObjectivesView {
    objectives_view(sim.world()).expect("a campaign has objectives")
}

#[test]
fn every_round_ends_in_its_pitch_and_asks_for_nothing_it_cannot_have() {
    for (round, next) in MILESTONES.iter().enumerate() {
        let all = goals(round);
        assert_eq!(all.last(), Some(&ObjectiveGoal::Pitch), "{}", next.round);
        assert!(all.contains(&ObjectiveGoal::Ship), "{}", next.round);
        if let Some(model) = next.requires_model {
            assert!(all.contains(&ObjectiveGoal::Train { model }), "{} needs a model", next.round);
        }
    }
    let mut bought: Vec<&str> = vec![];
    for o in OBJECTIVES {
        if let ObjectiveGoal::Own { upgrade } = o.goal {
            assert!(upgrade_def(upgrade).unwrap().requires_milestone as usize <= o.round, "{upgrade}");
            bought.push(upgrade);
        }
        for ty in types(o.goal) {
            assert!(required_milestone(ty) as usize <= o.round, "{}: {ty:?} is not open yet", o.text);
            let upgrade = ty.machine().and_then(|m| building(m).requires_upgrade);
            assert!(upgrade.is_none_or(|u| bought.contains(&u)), "{}: {ty:?} needs {upgrade:?}, not yet asked for", o.text);
            if o.round == 0 {
                let open: Vec<_> = TUTORIAL.iter().take(o.step + 1).flat_map(|s| s.unlocks).collect();
                assert!(open.contains(&&ty), "{}: onboarding opens {ty:?} later", o.text);
            }
        }
        assert!(!o.text.is_empty() && o.text.len() < 50 && !o.text.ends_with('.'), "{}", o.text);
        assert!(o.how.len() < 200 && o.how.ends_with('.'), "{}: {}", o.text, o.how.len());
        for key in ["Tab", "press", "Press", " key"] {
            assert!(!o.how.contains(key), "{}: keys can be changed", o.text);
        }
    }
    assert_eq!(TUTORIAL.last().unwrap().goal, TutorialGoal::Seed);
}

/// The sample factory of each round does everything its list asks for, before the first sale ticks it all off.
#[test]
fn the_sample_factories_meet_the_objectives() {
    let garage = || garage_line_actions(&GarageLineOptions::default());
    let seed = || garage().into_iter().chain(seed_addition_actions()).collect::<Vec<_>>();
    let apps = || seed().into_iter().chain(campus_apps_actions()).collect::<Vec<_>>();
    let platforms = || apps().into_iter().chain(campus_platforms_actions()).collect::<Vec<_>>();
    let factories = [garage(), seed(), apps(), platforms(), campus_company_actions(), after_ipo_line_actions("4.0")];
    std::thread::scope(|s| {
        for (closed, actions) in factories.into_iter().enumerate() {
            s.spawn(move || {
                let mut sim = campaign(closed, actions);
                sim.run(60_000);
                let sold = sim.state().stats.products.clone();
                sim.state_mut().company.round_start.products = sold;
                let open: Vec<String> = list(&mut sim)
                    .all
                    .into_iter()
                    .filter(|o| !o.done && !matches!(o.goal, ObjectiveGoal::Train { .. } | ObjectiveGoal::Ship | ObjectiveGoal::Pitch))
                    .map(|o| o.text)
                    .collect();
                assert_eq!(open, Vec::<String>::new(), "after {closed} rounds");
            });
        }
    });
}

#[test]
fn a_new_game_starts_with_the_first_objective_and_what_it_costs() {
    let mut sim = Sim::create(5, CreateOptions { tutorial: true, campaign: true, campus: true });
    let l = list(&mut sim);
    let now = l.current().unwrap();
    assert_eq!(now.goal, ObjectiveGoal::Stand { building: MachineType::University, count: 1 });
    assert_eq!(now.price, Some(building(MachineType::University).price));
    assert_eq!((l.round, l.done()), ("Garage", 0));
    assert!(l.all.iter().any(|o| !o.open), "later steps are not open yet");
    // done in any order, and undone when it is taken down
    sim.queue(Action::place(MachineType::ProductOwner, 0, 6, 1));
    sim.apply_pending();
    let l = list(&mut sim);
    assert_eq!((l.done(), l.current().unwrap().goal), (1, now.goal));
}

#[test]
fn a_factory_built_another_way_is_not_held_up() {
    let mut sim = campaign(2, vec![]);
    let before = list(&mut sim);
    assert!(before.all.iter().any(|o| !o.done && matches!(o.goal, ObjectiveGoal::Feed { .. })));
    sim.state_mut().stats.products.insert(ItemKind::App.key().to_string(), 1);
    let left: Vec<_> = list(&mut sim).all.into_iter().filter(|o| !o.done).map(|o| o.goal).collect();
    assert_eq!(left, vec![ObjectiveGoal::Train { model: "2.0" }, ObjectiveGoal::Ship, ObjectiveGoal::Pitch], "an app sells, so it works");
}

#[test]
fn after_the_ipo_there_is_always_another_model() {
    let mut sim = campaign(5, vec![]);
    let st = sim.state_mut();
    st.company.leaderboard = Some(Default::default());
    st.company.leaderboard.as_mut().unwrap().bests = vec![autonation_sim::types::BestScore { model: "4.0".into(), tick: 1 }];
    st.unlocked_models.push("4.0".into());
    for (x, ty) in [(24, MachineType::TurbineHall), (28, MachineType::GpuHall), (32, MachineType::Swarm)] {
        sim.queue(Action::place(ty, x, 25, 1));
    }
    sim.queue(Action::place(MachineType::Manager, 40, 25, 1));
    sim.apply_pending();
    let l = list(&mut sim);
    let open: Vec<_> = l.all.iter().filter(|o| !o.done).map(|o| o.goal).collect();
    // powering the hall is all that is left of the list
    assert_eq!(open, vec![ObjectiveGoal::Power { building: MachineType::GpuHall }]);
    let mut done = campaign(5, moved(after_ipo_line_actions("4.0"), 0, 0));
    done.state_mut().company.leaderboard = sim.state().company.leaderboard.clone();
    if !done.state().model_unlocked("4.0") {
        done.state_mut().unlocked_models.push("4.0".into());
    }
    let l = list(&mut done);
    let next = l.current().unwrap();
    assert_eq!((next.goal, next.price), (ObjectiveGoal::Train { model: "5.0" }, Some(research_price("train-5.0"))));
    assert_eq!(next.text, "Train model 5.0");
}

#[test]
fn a_sandbox_and_the_2d_game_have_none() {
    for (campaign, campus) in [(false, true), (true, false)] {
        let mut sim = Sim::create(1, CreateOptions { tutorial: false, campaign, campus });
        assert_eq!(objectives_view(sim.world()), None);
    }
}
