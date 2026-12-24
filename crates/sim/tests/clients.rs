//! The chain from what a client asks for to what the client accepts (Design doc, "The whole delivery chain"), the
//! sprints that ask for it, and the research and support around it.

use autonation_sim::company::feature_value;
use autonation_sim::config::{CASH, CLIENTS, DEMOS_SINCE, Finding, Level, REVIEWS_SINCE, SPRINTS, STORY_BLOCKS, TICKETS, UPGRADES};
use autonation_sim::inspect::{machine_status, research_view};
use autonation_sim::scenarios::{GarageLineOptions, garage_line, garage_line_actions, research_line_actions, series_a_line};
use autonation_sim::sprints::{current, finish_sprints, sprint_view};
use autonation_sim::stages::belts::ship;
use autonation_sim::{Action, ActionKind, CreateOptions, Entity, EntityType, EventLevel, ItemKind, Layer, MachineType, Sim};

fn sandbox() -> Sim {
    Sim::create(1, CreateOptions::default())
}

fn campaign(rounds: u32) -> Sim {
    let mut sim = Sim::create(1, CreateOptions { tutorial: false, campaign: true, campus: false });
    sim.state_mut().company.cash = 1e9;
    sim.state_mut().milestones_reached = (1..=rounds).collect();
    finish_sprints(sim.state_mut());
    sim
}

fn act(sim: &mut Sim, actions: impl IntoIterator<Item = Action>) {
    for a in actions {
        sim.queue(a);
    }
    let bad: Vec<_> = sim.apply_pending().into_iter().filter(|e| e.level == EventLevel::Warn).map(|e| e.text).collect();
    assert_eq!(bad, Vec::<String>::new());
}

/// A building at (10, 10) that faces east, with somebody in it if it takes people.
fn put(sim: &mut Sim, ty: MachineType, level: Option<Level>) -> u32 {
    act(sim, [Action::place(ty, 10, 10, 1)]);
    if let Some(level) = level {
        act(sim, [Action::new(ActionKind::Hire { x: 10, y: 10, level })]);
    }
    sim.entity_at(10, 10, Layer::Building).unwrap().id()
}

/// Feeds it `n` items one after the other, and says what came out (rejects apart).
fn feed(sim: &mut Sim, id: u32, kind: ItemKind, misread: bool, n: usize) -> (Vec<(ItemKind, bool)>, Vec<(ItemKind, bool)>) {
    let (mut out, mut back) = (vec![], vec![]);
    for _ in 0..n {
        let mut item = sim.world().new_item(kind);
        item.misread = misread;
        sim.state_mut().machine_mut(id).unwrap().input.push(item);
        sim.run(500);
        let m = sim.state_mut().machine_mut(id).unwrap();
        out.extend(m.output.drain(..).map(|i| (i.kind, i.misread)));
        back.extend(m.rejects.drain(..).map(|i| (i.kind, i.misread)));
    }
    (out, back)
}

#[test]
fn a_request_becomes_a_feature_and_every_step_is_needed() {
    let mut sim = garage_line(&GarageLineOptions::default());
    sim.run(8000);
    let made = |k| sim.state().stats.produced_of(k);
    for k in [ItemKind::Request, ItemKind::Story, ItemKind::DesignedStory, ItemKind::Code, ItemKind::Feature] {
        assert!(made(k) > 0, "{k:?}");
    }
    assert!(made(ItemKind::Request) >= made(ItemKind::Story) && made(ItemKind::Story) >= made(ItemKind::DesignedStory));
    // an office takes no story without a design
    let mut sim = sandbox();
    put(&mut sim, MachineType::Office, Some(Level::Staff));
    act(&mut sim, [Action::place(EntityType::Belt, 9, 10, 1)]);
    let story = sim.world().new_item(ItemKind::Story);
    let belt = sim.entity_at(9, 10, Layer::Building).unwrap().id();
    sim.state_mut().belt_mut(belt).unwrap().item = Some(story);
    sim.run(500);
    assert_eq!(sim.state().stats.produced_of(ItemKind::Code), 0);
}

#[test]
fn quick_notes_get_some_clients_wrong_and_discovery_none() {
    let wrong = |rounds: u32, recipe: &str| {
        let mut sim = campaign(rounds);
        let id = put(&mut sim, MachineType::ProductOwner, Some(Level::Junior));
        act(&mut sim, [Action::new(ActionKind::SetRecipe { x: 10, y: 10, recipe: recipe.into() })]);
        let (out, _) = feed(&mut sim, id, ItemKind::Request, false, 200);
        assert_eq!(out.len(), 200);
        out.iter().filter(|(_, misread)| *misread).count() as f64 / 200.0
    };
    assert_eq!(wrong(0, "quickNotes"), 0.0, "the first client knew what it wanted");
    let share = wrong(1, "quickNotes");
    assert!((share - CLIENTS.misread).abs() < 0.1, "{share}");
    assert_eq!(wrong(1, "discovery"), 0.0);
}

#[test]
fn a_misread_feature_pays_less_and_a_demo_room_sends_it_back() {
    let mut sim = campaign(3);
    let (cash, one) = (sim.state().company.cash, feature_value(sim.state()));
    ship(sim.world(), ItemKind::Feature, true);
    assert_eq!(sim.state().company.cash - cash, one * CASH.revenue_share * CLIENTS.misread_worth);

    let id = put(&mut sim, MachineType::DemoRoom, None);
    assert_eq!(feed(&mut sim, id, ItemKind::Feature, false, 3), (vec![(ItemKind::AcceptedFeature, false); 3], vec![]));
    let (out, back) = feed(&mut sim, id, ItemKind::Feature, true, 3);
    assert_eq!((out.len(), back), (0, vec![(ItemKind::CorrectedStory, false); 3]), "now somebody knows what they meant");
    // an office writes it like any other story
    let mut sim = sandbox();
    let id = put(&mut sim, MachineType::Office, Some(Level::Staff));
    assert_eq!(feed(&mut sim, id, ItemKind::CorrectedStory, false, 1).0.len(), 2);
}

#[test]
fn a_story_is_worth_as_much_to_an_agent_as_to_a_copilot() {
    // the line of Series A: every story that reaches the coder pod comes out as blocks
    let mut sim = sandbox();
    let id = put(&mut sim, MachineType::Coder, None);
    let def = autonation_sim::config::get_model("1.0").coder.data_per_block;
    act(&mut sim, [Action::place(EntityType::Belt, 9, 10, 1)]);
    let story = sim.world().new_item(ItemKind::DesignedStory);
    let belt = sim.entity_at(9, 10, Layer::Building).unwrap().id();
    sim.state_mut().belt_mut(belt).unwrap().item = Some(story);
    sim.run(60);
    let m = sim.state().machine(id).unwrap();
    assert_eq!((m.input.len() + m.working.len()) as f64, STORY_BLOCKS * def);
}

#[test]
fn a_belt_from_the_side_does_not_shut_a_building_out() {
    // two offices share a belt: the first one puts its code on it, the other's comes in from the side
    let mut sim = sandbox();
    let id = put(&mut sim, MachineType::Office, Some(Level::Staff));
    act(&mut sim, [Action::place(EntityType::Belt, 11, 10, 1), Action::place(EntityType::Belt, 11, 11, 0), Action::place(MachineType::Trash, 12, 10, 1)]);
    let side = sim.entity_at(11, 11, Layer::Building).unwrap().id();
    for _ in 0..40 {
        for _ in 0..20 {
            sim.step();
            if sim.entity_at(11, 11, Layer::Building).is_some_and(|e| matches!(e, Entity::Belt(b) if b.item.is_none())) {
                let code = sim.world().new_item(ItemKind::Code);
                sim.state_mut().belt_mut(side).unwrap().item = Some(code);
            }
        }
        let m = sim.state().machine(id).unwrap();
        if m.output.is_empty() {
            let blocks: Vec<_> = (0..4).map(|_| sim.world().new_item(ItemKind::Code)).collect();
            sim.state_mut().machine_mut(id).unwrap().output = blocks;
        }
    }
    let out = sim.state().machine(id).unwrap().flow.as_ref().map_or(0, |f| f.out["code"]);
    let passed = sim.state().belt(side).unwrap().passed.unwrap_or(0);
    assert!(out > 10 && passed > 10, "{out} from the office, {passed} from the side");
}

// ------------------------------------------------------------------ sprints

#[test]
fn a_sprint_pays_opens_what_it_says_and_the_next_one_begins() {
    let mut sim = Sim::create(1, CreateOptions { tutorial: false, campaign: true, campus: false });
    sim.step();
    let first = current(sim.state()).unwrap();
    assert_eq!(first.id, SPRINTS[0].id);
    assert!(!sim.buildable_types().contains(&MachineType::Lab.into()));
    let target = sprint_view(sim.world()).unwrap().target;
    for _ in 0..target - 1 {
        ship(sim.world(), ItemKind::Feature, false);
    }
    sim.step();
    assert_eq!(sprint_view(sim.world()).unwrap().count, target - 1);
    ship(sim.world(), ItemKind::Feature, false);
    let cash = sim.state().company.cash;
    sim.step();
    assert_eq!(sim.state().company.cash - cash, first.pays);
    assert_eq!(current(sim.state()).unwrap().id, SPRINTS[1].id);
    assert!(sim.buildable_types().contains(&MachineType::Lab.into()));
    // the next one counts from now
    assert_eq!(sprint_view(sim.world()).unwrap().count, 0);
}

#[test]
fn the_pitch_opens_with_the_last_sprint_of_the_round() {
    let mut sim = campaign(0);
    let pitch = |sim: &mut Sim| research_view(sim.world()).pitch.unwrap();
    assert!(pitch(&mut sim).locked.is_none());
    sim.state_mut().sprints.done.pop();
    assert!(pitch(&mut sim).locked.is_some() && !pitch(&mut sim).affordable);
    sim.queue(ActionKind::Pitch);
    sim.step();
    assert!(sim.state().milestones_reached.is_empty());
    // a sandbox has no sprints
    let mut sim = sandbox();
    assert_eq!(sprint_view(sim.world()), None);
}

#[test]
fn a_new_rule_lets_through_what_was_already_on_its_way() {
    for (since, kind) in [(REVIEWS_SINCE, ItemKind::Code), (DEMOS_SINCE, ItemKind::Feature)] {
        let mut sim = campaign(2);
        let at = SPRINTS.iter().position(|s| s.id == since).unwrap();
        sim.state_mut().sprints.done = SPRINTS[..at].iter().map(|s| s.id.to_string()).collect();
        act(&mut sim, [Action::place(EntityType::Belt, 3, 3, 1)]);
        let belt = sim.entity_at(3, 3, Layer::Building).unwrap().id();
        let item = sim.world().new_item(kind);
        sim.state_mut().belt_mut(belt).unwrap().item = Some(item);
        sim.step();
        for _ in 0..200 {
            ship(sim.world(), ItemKind::App, false);
            *sim.state_mut().stats.work.entry("coder:code".into()).or_insert(0) += 1;
        }
        sim.step();
        assert!(sim.state().sprints.done.iter().any(|s| s == since), "{since}");
        assert!(sim.state().belt(belt).unwrap().item.as_ref().unwrap().validated, "{since}");
    }
}

// ------------------------------------------------------------------ research and support

#[test]
fn papers_become_points_and_points_pay_for_research() {
    let mut sim = campaign(0);
    let mut line = garage_line_actions(&GarageLineOptions::default());
    line.extend(research_line_actions(Level::Staff));
    let price = UPGRADES.iter().find(|u| u.id == "linting").unwrap().research.unwrap().points;
    // the subject opens with the first bug
    let row = |sim: &mut Sim| research_view(sim.world()).upgrades.into_iter().find(|u| u.id == "linting").unwrap();
    assert!(!row(&mut sim).affordable);
    sim.state_mut().milestones_reached = vec![1, 2];
    finish_sprints(sim.state_mut());
    act(&mut sim, line);
    let mut waited = 0;
    while sim.state().points < price || !sim.state().findings.contains(&Finding::Bug) {
        sim.run(200);
        waited += 200;
        assert!(waited < 40_000, "{} points", sim.state().points);
    }
    let (cash, points) = (sim.state().company.cash, sim.state().points);
    act(&mut sim, [Action::new(ActionKind::Buy { upgrade: "linting".into() })]);
    assert_eq!((sim.state().company.cash, sim.state().points), (cash, points - price));
    assert!(sim.state().upgrades.iter().any(|u| u == "linting"));
}

#[test]
fn a_better_line_never_gets_less_research() {
    // papers come from people, never from bugs: without a trash problem or with fewer bugs it goes as fast
    let points = |upgrades: Vec<String>| {
        let mut sim = campaign(2);
        sim.state_mut().upgrades = upgrades;
        let mut line = garage_line_actions(&GarageLineOptions::default());
        line.extend(research_line_actions(Level::Senior));
        act(&mut sim, line);
        sim.run(20_000);
        sim.state().points
    };
    assert_eq!(points(vec![]), points(vec!["linting".into()]));
}

#[test]
fn what_is_delivered_comes_back_as_tickets_and_answers_bring_money() {
    let mut sim = campaign(3);
    for _ in 0..30 {
        ship(sim.world(), ItemKind::Feature, false);
    }
    sim.step();
    assert_eq!(sim.state().tickets, 30.0 * TICKETS.per_feature);
    put(&mut sim, MachineType::SupportDesk, Some(Level::Senior));
    let cash = sim.state().company.cash;
    sim.run(2000);
    assert!(sim.state().stats.answered > 0 && sim.state().company.cash > cash);
    assert!(sim.state().tickets < 30.0);
    // before Series B nobody writes in
    let mut sim = campaign(2);
    ship(sim.world(), ItemKind::Feature, false);
    sim.step();
    assert_eq!(sim.state().tickets, 0.0);
}

#[test]
fn review_is_only_asked_for_once_agents_write_code() {
    for (rounds, jams) in [(1, false), (2, true)] {
        let mut sim = campaign(rounds);
        act(&mut sim, [Action::place(MachineType::ProductStudio, 10, 10, 1), Action::place(EntityType::Belt, 9, 10, 1)]);
        let belt = sim.entity_at(9, 10, Layer::Building).unwrap().id();
        let code = sim.world().new_item(ItemKind::Code);
        sim.state_mut().belt_mut(belt).unwrap().item = Some(code);
        sim.run(20);
        let id = sim.entity_at(10, 10, Layer::Building).unwrap().id();
        assert_eq!(machine_status(sim.world(), id).unwrap().state.key() == "jammed", jams, "after {rounds} rounds");
    }
}

#[test]
fn the_sample_lines_start_with_a_client() {
    let mut sim = series_a_line(3);
    sim.run(4000);
    assert!(sim.state().stats.produced_of(ItemKind::Request) > 0);
}

/// Data and stories may share a belt: a bit of data too little for a block doesn't keep the next story out.
#[test]
fn a_coder_takes_a_story_with_some_data_left() {
    let mut sim = sandbox();
    let id = put(&mut sim, MachineType::Coder, None);
    let data = sim.world().new_item(ItemKind::Data);
    sim.state_mut().machine_mut(id).unwrap().input.push(data);
    act(&mut sim, [Action::place(EntityType::Belt, 9, 10, 1)]);
    let story = sim.world().new_item(ItemKind::DesignedStory);
    let Some(Entity::Belt(b)) = sim.state_mut().entities.values_mut().find(|e| e.ty() == EntityType::Belt) else { panic!("a belt") };
    b.item = Some(story);
    sim.run(20);
    let held = sim.state().machine(id).unwrap().input.iter().filter(|i| i.kind == ItemKind::DesignedStory).count();
    assert!(held > 0, "the story still waits on the belt");
}
