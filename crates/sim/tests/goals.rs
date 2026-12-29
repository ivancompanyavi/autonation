//! What the company is asked for (`goals.rs`): the goal of every sprint, what it is made of, what is new, and
//! the recipes kept on screen.

use autonation_sim::config::{MILESTONES, PINS, RULES, SPRINTS, SprintGoal, TUTORIAL, TutorialGoal};
use autonation_sim::goals::{GoalView, goal_view, made, pins_view};
use autonation_sim::scenarios::{GARAGE_LINE, GarageLineOptions, garage_line_actions};
use autonation_sim::sprints::{finish_sprints, of_round};
use autonation_sim::{Action, ActionKind, CreateOptions, EventLevel, ItemKind, MachineType, Sim};

fn new_game() -> Sim {
    Sim::create(5, CreateOptions { tutorial: true, campaign: true, campus: true })
}

/// `closed` rounds in, with the first `sprints` of the next one done.
fn company(closed: usize, sprints: usize) -> Sim {
    let mut sim = Sim::create(5, CreateOptions { tutorial: false, campaign: true, campus: true });
    let st = sim.state_mut();
    st.milestones_reached = MILESTONES.iter().take(closed).map(|m| m.index).collect();
    st.company.rounds_seen = closed;
    st.company.cash = 1e12;
    st.sprints.done = of_round(closed).take(sprints).map(|s| s.id.to_string()).collect();
    sim
}

fn goal(sim: &mut Sim) -> GoalView {
    goal_view(sim.world()).expect("a company has a goal")
}

#[test]
fn the_garage_opens_one_room_after_another() {
    let mut sim = new_game();
    let mut line = garage_line_actions(&GarageLineOptions::default());
    let mut seen = vec![];
    for (i, step) in TUTORIAL.iter().enumerate() {
        let v = goal(&mut sim);
        assert_eq!((v.number, v.of, v.text.as_str()), (i + 1, TUTORIAL.len(), step.objective));
        assert_eq!(v.count, Some((0, 1)));
        // the rooms that this step opened, by name, and what the goal is made of: enough to work out the rest
        let rooms: Vec<MachineType> = step.unlocks.iter().filter_map(|t| t.machine()).collect();
        assert_eq!(v.new.len(), rooms.len(), "{:?}", v.new);
        assert!(v.made.is_some_and(|m| rooms.contains(&m.place)), "the room that makes it is one of the new ones");
        seen.extend(step.unlocks.iter().copied());
        let open = sim.buildable_types();
        assert!(open.iter().all(|t| seen.contains(t)), "step {i}: {open:?}");

        // whatever of the line can be had by now
        let can = |a: &Action| match &a.kind {
            ActionKind::Place { ty, .. } => open.contains(ty),
            ActionKind::Hire { x, .. } => {
                let last = [GARAGE_LINE.product_owner, GARAGE_LINE.design_studio, GARAGE_LINE.office][i.min(2)];
                *x <= last.x || i > 1
            }
            _ => true,
        };
        let (now, later): (Vec<_>, Vec<_>) = line.into_iter().partition(can);
        line = later;
        now.into_iter().for_each(|a| sim.queue(a));
        let bad: Vec<_> = sim.apply_pending().into_iter().filter(|e| e.level == EventLevel::Warn).collect();
        assert!(bad.is_empty(), "step {i}: {bad:?}");
        assert!(goal(&mut sim).new.is_empty(), "they stand by now");
        for _ in 0..12_000 {
            sim.step();
            if sim.state().tutorial.step > i {
                break;
            }
        }
        assert_eq!(sim.state().tutorial.step, i + 1, "\"{}\" is reached", step.objective);
    }
    assert!(line.is_empty() && sim.state().tutorial.done);
    let v = goal(&mut sim);
    assert_eq!((v.text.as_str(), v.number), (SPRINTS[0].asks, 1));
}

#[test]
fn onboarding_asks_and_does_not_instruct() {
    for step in TUTORIAL {
        for word in ["Build", "Belt", "Hire", "belt", "hire", "port", "->"] {
            assert!(!step.objective.contains(word) && !step.narration.text.contains(word), "{}: {word}", step.objective);
        }
    }
    let last = TUTORIAL.last().unwrap();
    assert_eq!(last.goal, TutorialGoal::Ship);
}

#[test]
fn every_sprint_is_a_goal_with_what_it_is_made_of() {
    for def in SPRINTS {
        let at = of_round(def.round).position(|s| s.id == def.id).unwrap();
        let mut sim = company(def.round, at);
        let v = goal(&mut sim);
        assert_eq!((v.text.as_str(), v.number), (def.asks, at + 1), "{}", def.id);
        if let SprintGoal::Ship { item, .. } | SprintGoal::ShipWith { item, .. } = def.goal {
            let made = v.made.as_ref().unwrap_or_else(|| panic!("{}: how is it made?", def.id));
            assert!(made.item == item && !made.from.is_empty());
        }
        assert_eq!(v.rule.is_some(), RULES.iter().any(|r| r.0 == def.id), "{}", def.id);
        // a sprint that opens a room or a recipe shows it as new in the next one
        let mut next = company(def.round, at + 1);
        for o in def.opens {
            let word = autonation_sim::sprints::words(*o);
            let shown = goal(&mut next).new.contains(&word);
            let link = matches!(o, autonation_sim::config::Opens::Building(m) if building_link(*m));
            let room = matches!(o, autonation_sim::config::Opens::Building(_) | autonation_sim::config::Opens::Recipe(..));
            assert_eq!(shown, room && !link, "{}: {word}", def.id);
        }
    }
    assert_eq!(RULES.len(), 2);
}

fn building_link(m: MachineType) -> bool {
    autonation_sim::config::building(m).link.is_some()
}

#[test]
fn a_recipe_reads_like_one() {
    let mut sim = company(2, 2);
    let words = |sim: &mut Sim, item| made(sim.world(), item).unwrap().words();
    assert_eq!(words(&mut sim, ItemKind::App), "1 app = 3 AI features + 1 integration");
    assert_eq!(words(&mut sim, ItemKind::Story), "1 user story = 1 client request");
    // reading code doesn't make it
    assert_ne!(made(sim.world(), ItemKind::Code).unwrap().place, MachineType::SeniorDesk);
    // nothing goes into a request, and a platform is for later
    assert_eq!(made(sim.world(), ItemKind::Request), None);
    assert_eq!(made(sim.world(), ItemKind::Platform), None);
}

#[test]
fn a_hand_over_says_who_is_still_there() {
    let mut sim = company(1, 2);
    for a in garage_line_actions(&GarageLineOptions::default()) {
        sim.queue(a);
    }
    sim.apply_pending();
    assert_eq!(goal(&mut sim).also, ["Somebody still works in: office"]);
}

#[test]
fn the_pitch_and_what_comes_after_the_ipo_are_goals_too() {
    let mut sim = company(2, 9);
    let v = goal(&mut sim);
    assert_eq!((v.text.as_str(), v.sprint), ("Pitch the Series B round", None));
    assert!(v.price.is_some() && v.also.iter().any(|a| a.contains("model 2.0")) && v.also.iter().any(|a| a.starts_with("Apps shipped: 0 of")), "{:?}", v.also);

    let mut sim = company(MILESTONES.len(), 0);
    finish_sprints(sim.state_mut());
    sim.state_mut().unlocked_models = ["1.0", "2.0", "3.0"].map(String::from).to_vec();
    assert_eq!(goal(&mut sim).text, "Train model 4.0");
    sim.state_mut().unlocked_models.push("4.0".into());
    assert_eq!(goal(&mut sim).text, "Put model 4.0 on the benchmark");
    sim.state_mut().company.leaderboard = Some(Default::default());
    sim.state_mut().company.leaderboard.as_mut().unwrap().bests = vec![autonation_sim::types::BestScore { model: "4.0".into(), tick: 1 }];
    assert_eq!(goal(&mut sim).text, "Train model 5.0");
}

#[test]
fn recipes_are_pinned_and_unpinned_and_saved() {
    let mut sim = company(2, 2);
    let pin = |sim: &mut Sim, item| {
        sim.queue(ActionKind::Pin { item });
        sim.apply_pending().into_iter().filter(|e| e.level == EventLevel::Warn).count()
    };
    let items = [ItemKind::App, ItemKind::Integration, ItemKind::Feature, ItemKind::Code];
    for item in &items[..PINS] {
        assert_eq!(pin(&mut sim, *item), 0);
    }
    assert_eq!(pin(&mut sim, items[PINS]), 1, "there is only so much room");
    assert_eq!(pin(&mut sim, items[0]), 0);
    let left: Vec<_> = pins_view(sim.world()).into_iter().map(|m| m.item).collect();
    assert_eq!(left, items[1..PINS]);
    let json = serde_json::to_string(sim.state()).unwrap();
    let back: autonation_sim::GameState = serde_json::from_str(&json).unwrap();
    assert_eq!(back.tutorial.pins, items[1..PINS]);
}

#[test]
fn a_sandbox_is_asked_for_nothing() {
    let mut sim = Sim::create(1, CreateOptions { tutorial: false, campaign: false, campus: true });
    assert_eq!(goal_view(sim.world()), None);
}
