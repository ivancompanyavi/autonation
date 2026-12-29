//! What helps the player along: the objectives card, the first-time explanations, the hints, and how each is put away.

use autonation_client::guidance::{Mark, Objectives};
use autonation_client::hud::{Note, hud};
use autonation_client::{Command, Game, Input, Panel, Start};
use autonation_client::keys::{Bind, Key};
use autonation_client::place::corner;
use autonation_client::player::Player;
use autonation_client::saves::Memory;
use autonation_sim::config::{JOBS, MILESTONES, NAMED_CLIENTS, PRODUCTS, SPRINTS, building};
use autonation_sim::{ActionKind, EntityType, MachineType};

fn frame(g: &mut Game, dt: f32, commands: Vec<Command>) {
    g.frame(&Input { dt, pointer_locked: true, commands, ..Input::default() }, &mut Memory::default());
}

fn wait(g: &mut Game, seconds: f32) {
    for _ in 0..(seconds / 0.25) as usize {
        frame(g, 0.25, vec![]);
    }
}

fn card(g: &mut Game) -> Option<Note> {
    hud(g, false).note
}

fn objectives(g: &mut Game) -> Objectives {
    hud(g, false).objectives.expect("objectives")
}

fn now(g: &mut Game) -> String {
    objectives(g).lines.into_iter().find(|l| l.mark == Mark::Now).map(|l| l.text).unwrap_or_default()
}

fn put(g: &mut Game, ty: impl Into<EntityType>, x: i32, y: i32) {
    g.sim.queue(ActionKind::Place { ty: ty.into(), x, y, dir: Some(1), model: None, tier: None });
    let said: Vec<_> = g.sim.apply_pending().into_iter().filter(|e| e.level == autonation_sim::EventLevel::Warn).collect();
    assert!(said.is_empty(), "{said:?}");
}

/// Every sprint of the first `rounds` rounds.
fn sprints_before(rounds: usize) -> Vec<String> {
    SPRINTS.iter().filter(|s| s.round < rounds).map(|s| s.id.to_string()).collect()
}

/// Past the onboarding, `closed` rounds in, with everything explained so far put away.
fn campaign(closed: usize) -> Game {
    let mut g = Game::new(Start::Tutorial(1));
    frame(&mut g, 0.05, vec![Command::SkipTutorial]);
    let st = g.sim.state_mut();
    st.milestones_reached = MILESTONES.iter().take(closed).map(|m| m.index).collect();
    st.company.rounds_seen = closed;
    st.company.cash = 1e10;
    st.sprints.done = sprints_before(closed);
    let known = PRODUCTS.iter().map(|p| format!("product:{}", p.kind.key()));
    st.tutorial.tips_seen.extend(known);
    st.tutorial.tips_seen.extend(SPRINTS.iter().map(|s| format!("recipes:{}", s.id)));
    st.tutorial.tips_seen.extend(NAMED_CLIENTS.iter().map(|c| format!("order:{}", c.id)));
    st.tutorial.tips_seen.extend(JOBS.iter().map(|j| format!("shop:{}:asks", j.id)));
    // the narrator has said all there is to say
    st.tutorial.narrated.extend(autonation_sim::config::REMARKS.iter().map(|r| format!("remark:{}", r.id)));
    frame(&mut g, 0.05, vec![Command::Pause]);
    frame(&mut g, 0.05, vec![Command::Pause]);
    g.said = None;
    g
}

#[test]
fn the_card_shows_what_to_do_now_and_ticks_it_off() {
    let mut g = Game::new(Start::Tutorial(1));
    frame(&mut g, 0.05, vec![]);
    let o = objectives(&mut g);
    assert_eq!((o.round.as_str(), o.done, o.lines[0].mark), ("Garage, sprint 1 of 3: The first client", 0, Mark::Now));
    assert_eq!(o.lines[0].text, "Build a reception");
    assert!(!o.how.is_empty() && o.lines.len() == 4 && o.lines[1].mark == Mark::Later);
    assert_eq!(o.keys[0].does, "Take a reception in hand");
    frame(&mut g, 0.05, vec![Command::Hold(MachineType::Reception.into())]);
    assert_eq!(objectives(&mut g).keys[0].keys, ["Click"]);

    put(&mut g, MachineType::Reception, 0, 3);
    let mut heard = false;
    for _ in 0..8 {
        frame(&mut g, 0.05, vec![]);
        heard |= g.sound.cues.iter().any(|c| c.cue == autonation_client::sound::Cue::StepDone);
    }
    let o = objectives(&mut g);
    assert_eq!((o.done, o.lines[0].mark, o.lines[1].mark), (1, Mark::Done, Mark::Now));
    assert_eq!(now(&mut g), "Build a product department");
    assert!(heard, "it is heard");
    g.touch = true;
    let o = objectives(&mut g);
    assert!(o.keys.is_empty() && o.lines.len() == 1 && o.lines[0].mark == Mark::Now, "a phone has no keys and little room");
}

#[test]
fn onboarding_introduces_each_step_until_it_is_put_away() {
    let mut g = Game::new(Start::Tutorial(1));
    frame(&mut g, 0.05, vec![]);
    let n = card(&mut g).unwrap();
    assert_eq!((n.title.as_str(), n.speaker.as_str()), ("Onboarding", "aurora.exe"));
    assert_eq!(n.keys[0].does, "Got it");
    frame(&mut g, 0.05, vec![Command::GotIt]);
    frame(&mut g, 0.05, vec![]);
    assert!(card(&mut g).is_none_or(|n| n.title != "Onboarding"));
}

#[test]
fn skipping_onboarding_leaves_the_objectives_and_explains_the_first_product() {
    let mut g = Game::new(Start::Tutorial(1));
    frame(&mut g, 0.05, vec![Command::SkipTutorial]);
    frame(&mut g, 0.05, vec![]);
    assert_eq!(now(&mut g), "Build a reception");
    assert!(objectives(&mut g).keys.is_empty(), "they know the keys");
    // the narrator goes first
    assert!(!card(&mut g).unwrap().says.is_empty());
    frame(&mut g, 0.05, vec![Command::GotIt]);
    let n = card(&mut g).unwrap();
    assert_eq!(n.title, "New product: Features");
    let blocks = building(MachineType::ProductStudio).input.as_ref().unwrap().per_cycle;
    assert!(n.text.contains(&format!("Made in a build room from {blocks} code blocks.")), "{}", n.text);
}

#[test]
fn every_product_area_and_link_is_explained_once() {
    // products: each is new in the round that makes it
    let mut titles = vec![];
    for closed in 0..MILESTONES.len() {
        let mut g = campaign(closed);
        g.sim.state_mut().tutorial.tips_seen.clear();
        // to the end of the round: its sprints open what is new in it
        g.sim.state_mut().sprints.done = sprints_before(closed + 1);
        g.sim.state_mut().upgrades.push("mentoring".into());
        while let Some(n) = {
            frame(&mut g, 0.05, vec![Command::Pause]);
            card(&mut g)
        } {
            assert!(!n.text.is_empty() && !n.text.contains("  "), "{n:?}");
            assert!(!titles.contains(&n.title) || closed > 0);
            if !titles.contains(&n.title) {
                titles.push(n.title.clone());
            }
            frame(&mut g, 0.05, vec![Command::GotIt]);
        }
    }
    assert_eq!(titles.iter().filter(|t| t.starts_with("New product")).count(), PRODUCTS.len(), "{titles:?}");

    // areas: when they are bought
    let mut g = campaign(5);
    for area in autonation_sim::config::AREAS.iter().filter(|a| a.for_sale) {
        frame(&mut g, 0.05, vec![Command::Buy(area.id.into())]);
        frame(&mut g, 0.05, vec![Command::Pause]);
        frame(&mut g, 0.05, vec![Command::Pause]);
        g.said = None;
        let n = card(&mut g).unwrap_or_else(|| panic!("{}", area.id));
        assert_eq!(n.title, format!("New: {}", area.name));
        assert!(!n.text.is_empty());
        frame(&mut g, 0.05, vec![Command::GotIt]);
    }
    // links: when one is first in hand
    for ty in MachineType::ALL.into_iter().filter(|m| building(*m).link.as_ref().is_some_and(|l| l.entrance)) {
        frame(&mut g, 0.05, vec![Command::Hold(ty.into())]);
        g.said = None;
        let n = card(&mut g).unwrap_or_else(|| panic!("{ty:?}"));
        assert_eq!(n.title, format!("New: {}", building(ty).name));
        assert!(n.text.contains("It carries up to"), "{}", n.text);
        frame(&mut g, 0.05, vec![Command::GotIt]);
        frame(&mut g, 0.05, vec![]);
        assert!(card(&mut g).is_none_or(|n| !n.title.starts_with("New")), "{ty:?} once");
    }
    frame(&mut g, 0.05, vec![Command::Slot(0)]);
}

#[test]
fn recipes_that_a_sprint_opens_are_announced_once() {
    let after = |sprint: &str| {
        let mut g = campaign(0);
        let at = SPRINTS.iter().position(|s| s.id == sprint).unwrap();
        let st = g.sim.state_mut();
        st.milestones_reached = (1..=SPRINTS[at].round as u32).collect();
        st.sprints.done = SPRINTS[..=at].iter().map(|s| s.id.to_string()).collect();
        st.tutorial.tips_seen.retain(|t| !t.starts_with("recipes:"));
        g
    };
    let look = |g: &mut Game| {
        frame(g, 0.05, vec![Command::Pause]);
        g.said = None;
        card(g)
    };
    let mut g = after("first-client");
    let n = look(&mut g).expect("a card");
    assert_eq!(n.title, "New recipes: Research review and Research");
    assert!(n.text.starts_with("For the office. Choose one in its panel."), "{}", n.text);
    frame(&mut g, 0.05, vec![Command::GotIt]);
    assert!(look(&mut g).is_none_or(|n| !n.title.starts_with("New recipe")), "once");
    let mut g = after("something-bigger");
    let n = look(&mut g).unwrap();
    assert_eq!(n.title, "New recipes: Integration and App");
    assert!(n.text.contains("Integration: ") && !n.text.contains("App: "), "apps are a product, with a card of their own: {}", n.text);
    // whoever uses one knows
    put(&mut g, MachineType::ProductStudio, 4, 4);
    g.sim.queue(ActionKind::SetRecipe { x: 4, y: 4, recipe: "app".into() });
    g.sim.apply_pending();
    assert!(look(&mut g).is_none_or(|n| !n.title.starts_with("New recipe")));
}

#[test]
fn an_explanation_leaves_by_itself_but_not_behind_a_window() {
    let mut g = campaign(1);
    frame(&mut g, 0.05, vec![Command::Buy("office-hall".into())]);
    frame(&mut g, 0.05, vec![]);
    g.said = None;
    assert_eq!(card(&mut g).unwrap().title, "New: Office hall");
    g.panel = Some(Panel::Research);
    wait(&mut g, 60.0);
    assert_eq!(card(&mut g).unwrap().title, "New: Office hall", "nobody could read it");
    g.panel = None;
    wait(&mut g, 60.0);
    assert!(card(&mut g).is_none_or(|n| n.title != "New: Office hall"));
}

#[test]
fn a_machine_that_is_down_gets_a_hint_after_a_while() {
    let mut g = campaign(3);
    // an objective of another round, so nobody is about to power it
    put(&mut g, MachineType::DataMine, 5, 5);
    wait(&mut g, 10.0);
    assert_eq!(card(&mut g), None, "they may be on it");
    wait(&mut g, 15.0);
    let n = card(&mut g).expect("a hint");
    assert_eq!(n.title, "Something has stopped");
    assert!(n.text.starts_with("The data mine in the garage: No power"), "{}", n.text);
    assert_eq!(n.text.matches("No power").count(), 1, "{}", n.text);
    frame(&mut g, 0.05, vec![Command::GotIt]);
    wait(&mut g, 5.0);
    assert_eq!(card(&mut g), None, "it was put away");
}

#[test]
fn a_hint_goes_when_what_it_says_is_fixed() {
    let mut g = campaign(3);
    put(&mut g, MachineType::DataMine, 5, 5);
    wait(&mut g, 25.0);
    assert!(card(&mut g).is_some());
    g.sim.queue(ActionKind::Undo);
    wait(&mut g, 1.0);
    assert_eq!(card(&mut g), None);
}

#[test]
fn somebody_stuck_on_an_objective_is_told_how_step_by_step() {
    let mut g = campaign(0);
    wait(&mut g, 170.0);
    assert_eq!(card(&mut g), None);
    wait(&mut g, 15.0);
    let n = card(&mut g).expect("help");
    assert_eq!(n.title, "How to: Build a reception");
    assert!(n.text.contains("under Clients and design") && !n.keys.is_empty(), "{n:?}");
    frame(&mut g, 0.05, vec![Command::GotIt]);
    wait(&mut g, 200.0);
    assert_eq!(card(&mut g), None, "once is enough");
    // the belts, by the names of what stands there
    for (ty, x, y) in [(MachineType::Reception, 0, 3), (MachineType::ProductOwner, 0, 6), (MachineType::Office, 8, 4)] {
        put(&mut g, ty, x, y);
    }
    wait(&mut g, 115.0);
    g.sim.state_mut().tutorial.tips_seen.push("starved".into());
    wait(&mut g, 70.0);
    let n = card(&mut g).expect("help");
    assert!(n.text.contains("an output port of the reception") && n.text.contains("input port of the product department"), "{}", n.text);
    // and nothing to say to somebody who is only short of cash
    let mut g = campaign(0);
    g.sim.state_mut().company.cash = 0.0;
    wait(&mut g, 200.0);
    assert_eq!(card(&mut g), None);
}

#[test]
fn cards_name_no_keys_in_their_sentences() {
    // keys can be changed: they come as key hints
    let mut g = campaign(0);
    wait(&mut g, 185.0);
    let n = card(&mut g).unwrap();
    for word in ["press", "Press", "Tab", " key"] {
        assert!(!n.text.contains(word), "{}", n.text);
    }
}

#[test]
fn it_can_all_be_turned_off_and_then_nothing_is_locked() {
    let mut g = Game::new(Start::Tutorial(1));
    frame(&mut g, 0.05, vec![]);
    g.settings.guidance = false;
    frame(&mut g, 0.05, vec![]);
    frame(&mut g, 0.05, vec![]);
    assert!(g.sim.state().tutorial.done, "nobody is held back by a list they can't see");
    g.said = None;
    let h = hud(&mut g, false);
    assert!(h.objectives.is_none() && h.note.is_none());
    g.settings.guidance = true;
    frame(&mut g, 0.05, vec![]);
    assert_eq!(now(&mut g), "Build a reception");
}

#[test]
fn the_cards_name_the_keys_the_player_chose() {
    let mut g = Game::new(Start::Tutorial(1));
    g.settings.keys.set(Bind::GotIt, Key::named("KeyV"));
    frame(&mut g, 0.05, vec![]);
    assert_eq!(card(&mut g).unwrap().keys.last().unwrap().keys, ["V"]);
}

#[test]
fn a_phone_shows_the_objectives_unless_two_other_cards_take_the_room() {
    let mut g = Game::new(Start::Tutorial(1));
    frame(&mut g, 0.05, vec![]);
    g.touch = true;
    let h = hud(&mut g, false);
    assert!(h.objectives.is_some() && h.note.is_some() && h.inspector.is_none());
    // look at a building from ten metres to its south
    put(&mut g, MachineType::Reception, 4, 3);
    g.player = Player::at(corner(5, 9), 0.0, 0.0);
    frame(&mut g, 0.05, vec![]);
    let h = hud(&mut g, false);
    assert!(h.inspector.is_some() && h.note.is_some() && h.objectives.is_none());
    // while building, what to build and what it does matter more
    frame(&mut g, 0.05, vec![Command::Hold(MachineType::Reception.into())]);
    let h = hud(&mut g, false);
    assert!(h.inspector.is_some() && h.note.is_none() && h.objectives.is_some());
    frame(&mut g, 0.05, vec![Command::Slot(0)]);
    frame(&mut g, 0.05, vec![Command::GotIt]);
    frame(&mut g, 0.05, vec![]);
    let h = hud(&mut g, false);
    assert!(h.inspector.is_some() && h.note.is_none() && h.objectives.is_some());
}
