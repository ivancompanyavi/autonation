//! What helps the player along: the goal and what it is made of, Aurora for whoever asks, the first-time explanations, the hints, and how each is put away.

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
    st.tutorial.tips_seen.extend(["research", "power", "compute", "automate", "training"].map(|c| format!("concept:{c}")));
    // the narrator has said all there is to say
    st.tutorial.narrated.extend(autonation_sim::config::REMARKS.iter().map(|r| format!("remark:{}", r.id)));
    frame(&mut g, 0.05, vec![Command::Pause]);
    frame(&mut g, 0.05, vec![Command::Pause]);
    g.said = None;
    g
}

#[test]
fn the_first_room_teaches_building_belts_and_hiring_and_the_others_only_want_something() {
    let mut g = Game::new(Start::Tutorial(1));
    frame(&mut g, 0.05, vec![]);
    let o = objectives(&mut g);
    assert_eq!((o.round.as_str(), o.done, o.total, o.lines.len()), ("Garage: First steps", 0, 4, 1));
    assert_eq!((o.lines[0].text.as_str(), o.lines[0].mark), ("Get a user story written", Mark::Now));
    assert!(o.how.starts_with("1 user story = 1 client request.\nTo build,"), "{}", o.how);
    assert_eq!(o.facts, [("New".to_string(), "Reception, Product department".to_string())]);
    assert_eq!(o.progress.unwrap().0, "0 / 1");
    assert_eq!(o.keys[0].does, "Take a reception in hand");
    frame(&mut g, 0.05, vec![Command::Hold(MachineType::Reception.into())]);
    assert_eq!(objectives(&mut g).keys[0].keys, ["Click"]);

    put(&mut g, MachineType::Reception, 0, 3);
    put(&mut g, MachineType::ProductOwner, 3, 3);
    frame(&mut g, 0.3, vec![Command::Slot(0)]);
    let o = objectives(&mut g);
    assert!(o.how.contains("Belts carry things") && o.facts.is_empty(), "{o:?}");
    put(&mut g, EntityType::Belt, 2, 3);
    wait(&mut g, 30.0);
    let o = objectives(&mut g);
    // who has somebody is said, and nothing about how to get there
    assert!(o.how.contains("with somebody in it. Mr Hire") && o.keys.is_empty(), "{o:?}");
    g.in_town = false;
    let o = objectives(&mut g);
    assert!(o.how.contains("with somebody in it") && o.keys[0].does == "Open its panel", "{o:?}");
    g.in_town = true;

    // the next room opens by itself, and how it connects is for the player to see
    g.sim.queue(ActionKind::Hire { x: 3, y: 3, level: autonation_sim::config::Level::Junior });
    let mut heard = false;
    for _ in 0..800 {
        frame(&mut g, 0.1, vec![]);
        heard |= g.sound.cues.iter().any(|c| c.cue == autonation_client::sound::Cue::StepDone);
        if g.sim.state().tutorial.step == 1 && heard {
            break;
        }
    }
    let o = objectives(&mut g);
    assert!(heard, "it is heard");
    assert_eq!((now(&mut g).as_str(), o.done), ("Get a story designed", 1));
    assert_eq!((o.how.as_str(), o.facts[0].1.as_str()), ("1 designed story = 1 user story.", "Design studio"));
    assert!(o.keys.is_empty());
}

#[test]
fn a_sprint_shows_what_is_wanted_what_it_is_made_of_and_what_will_change() {
    let mut g = campaign(2);
    let o = objectives(&mut g);
    assert_eq!((o.round.as_str(), o.lines[0].text.as_str()), ("Series A: The first agent", "Write 100 code blocks in coder pods"));
    assert!(o.how.contains("somebody has reviewed"), "the rule comes with a warning: {}", o.how);
    g.sim.state_mut().sprints.done.extend(["first-agent", "something-bigger"].map(String::from));
    frame(&mut g, 0.3, vec![]);
    let o = objectives(&mut g);
    assert!(o.how.starts_with("1 app = 3 AI features + 1 integration."), "{}", o.how);
    assert!(o.facts[0].1.contains("App (Build room recipe)") && o.facts[0].1.contains("Demo room"), "{:?}", o.facts);
}

#[test]
fn a_recipe_is_pinned_from_the_glossary_which_opens_on_what_is_wanted() {
    let mut g = campaign(2);
    g.sim.state_mut().sprints.done.extend(["first-agent", "something-bigger"].map(String::from));
    frame(&mut g, 0.3, vec![]);
    frame(&mut g, 0.05, vec![Command::ToggleGlossary]);
    let page = hud(&mut g, false).glossary.unwrap().page;
    assert_eq!(page.title, "Apps");
    let integration = autonation_client::glossary::Subject::Thing(autonation_sim::config::Thing::Item(autonation_sim::ItemKind::Integration));
    frame(&mut g, 0.05, vec![Command::Read(integration)]);
    let pin = hud(&mut g, false).glossary.unwrap().page.pin.unwrap();
    assert_eq!(pin.label, "Pin the recipe");
    frame(&mut g, 0.3, vec![pin.command]);
    frame(&mut g, 0.3, vec![]);
    let (what, recipe) = objectives(&mut g).facts.last().cloned().unwrap();
    assert!(what == "Pinned" && recipe.starts_with("1 integration = "), "{recipe}");
    let unpin = hud(&mut g, false).glossary.unwrap().page.pin.unwrap();
    frame(&mut g, 0.3, vec![unpin.command]);
    frame(&mut g, 0.3, vec![]);
    assert!(objectives(&mut g).facts.iter().all(|f| f.0 != "Pinned"));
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
fn skipping_onboarding_goes_on_with_the_first_sprint() {
    let mut g = Game::new(Start::Tutorial(1));
    frame(&mut g, 0.05, vec![Command::SkipTutorial]);
    frame(&mut g, 0.05, vec![]);
    assert_eq!(now(&mut g), "Ship 5 features");
    let blocks = building(MachineType::ProductStudio).input.as_ref().unwrap().per_cycle;
    assert_eq!(objectives(&mut g).how, format!("1 feature = {blocks} code blocks."));
    assert!(objectives(&mut g).keys.is_empty(), "they know the keys");
    // the narrator goes first
    assert!(!card(&mut g).unwrap().says.is_empty());
    frame(&mut g, 0.05, vec![Command::GotIt]);
    let n = card(&mut g).unwrap();
    assert_eq!(n.title, "New product: Features");
    assert!(n.text.contains(&format!("Made in a build room from {blocks} code blocks.")), "{}", n.text);
}

#[test]
fn only_what_works_in_a_new_way_is_explained() {
    let mut g = campaign(1);
    g.sim.state_mut().tutorial.tips_seen.retain(|t| !t.starts_with("concept:"));
    g.sim.state_mut().points = 5.0;
    frame(&mut g, 0.3, vec![]);
    assert_eq!(card(&mut g).unwrap().title, "New: Power");
    put(&mut g, MachineType::Generator, 5, 5);
    frame(&mut g, 0.3, vec![]);
    let n = card(&mut g).unwrap();
    assert_eq!(n.title, "New: Compute", "whoever has a generator knows about power");
    frame(&mut g, 0.05, vec![Command::GotIt]);
    frame(&mut g, 0.3, vec![]);
    assert!(card(&mut g).is_none_or(|n| n.title != "New: Compute"), "once");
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
fn whoever_asks_gets_a_hint_and_then_the_exact_step() {
    let mut g = campaign(0);
    let listed = |g: &mut Game| hud(g, false).keys.iter().flat_map(|k| &k.hints).any(|k| k.does == "Ask Aurora" && k.keys == ["X"]);
    wait(&mut g, 170.0);
    assert!(listed(&mut g), "the list of keys has it from the start");
    assert!(card(&mut g).is_none() && objectives(&mut g).keys.is_empty());
    wait(&mut g, 60.0);
    assert_eq!(card(&mut g), None, "nobody tells them unasked");
    assert_eq!(objectives(&mut g).keys[0].does, "Ask Aurora", "only that they can ask");

    frame(&mut g, 0.05, vec![Command::AskAurora]);
    let hint = card(&mut g).expect("a hint");
    assert!(hint.says.starts_with("We don't have a reception yet.") && hint.text.is_empty(), "{hint:?}");
    assert_eq!(hint.keys[0].does, "Tell me exactly");
    g.settings.guidance = false;
    assert!(!listed(&mut g), "nobody to ask with the guidance off");
    g.settings.guidance = true;
    frame(&mut g, 0.05, vec![Command::AskAurora]);
    let n = card(&mut g).expect("all of it");
    assert!(n.says.starts_with("Build a reception.") && n.text.contains("under Clients and design") && !n.keys.is_empty(), "{n:?}");
    for word in ["press", "Press", "Tab", " key"] {
        assert!(!n.text.contains(word) && !n.says.contains(word), "keys can be changed: {n:?}");
    }
    frame(&mut g, 0.05, vec![Command::GotIt]);
    assert_eq!(card(&mut g), None);

    // the belts, by the names of what stands there; and what is done is not asked about any more
    frame(&mut g, 0.05, vec![Command::AskAurora]);
    for (ty, x, y) in [(MachineType::Reception, 0, 3), (MachineType::ProductOwner, 0, 6), (MachineType::Office, 8, 4)] {
        put(&mut g, ty, x, y);
    }
    frame(&mut g, 0.3, vec![]);
    assert_eq!(card(&mut g), None, "it was about the reception");
    frame(&mut g, 0.05, vec![Command::AskAurora]);
    assert!(card(&mut g).unwrap().says.contains("The product department would like some client requests"));
    frame(&mut g, 0.05, vec![Command::AskAurora]);
    let n = card(&mut g).unwrap();
    assert!(n.text.contains("an output port of the reception") && n.text.contains("input port of the product department"), "{}", n.text);

    // somebody who is only short of cash hears so
    let mut g = campaign(0);
    g.sim.state_mut().company.cash = 0.0;
    wait(&mut g, 200.0);
    assert!(objectives(&mut g).keys.is_empty());
    frame(&mut g, 0.05, vec![Command::AskAurora]);
    assert!(card(&mut g).unwrap().says.contains("It costs $"));
}

#[test]
fn aurora_has_an_answer_for_every_step_of_every_round() {
    for closed in 0..=MILESTONES.len() {
        for done in 0..6 {
            let mut g = campaign(closed);
            let more = SPRINTS.iter().filter(|s| s.round == closed).take(done).map(|s| s.id.to_string());
            g.sim.state_mut().sprints.done.extend(more);
            frame(&mut g, 0.3, vec![]);
            frame(&mut g, 0.05, vec![Command::AskAurora]);
            let hint = card(&mut g).unwrap();
            assert!(hint.says.len() > 20 && hint.says.ends_with('.') || hint.says.ends_with("\"."), "{}", hint.says);
            assert!(!hint.says.contains("  ") && !hint.says.contains("a a ") && !hint.says.contains("the a "), "{}", hint.says);
        }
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
    assert_eq!(now(&mut g), "Ship 5 features");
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
