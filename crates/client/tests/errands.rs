//! Errands in town, headless: the first one hired, new levels, clients' orders and pitches, all in person.

use std::collections::BTreeSet;

use autonation_client::campus_guide;
use autonation_client::cast::CAST;
use autonation_client::crowd::{Who, yaw_to};
use autonation_client::errands::{self, WAITS};
use autonation_client::hud::{Hud, hud};
use autonation_client::player::Player;
use autonation_client::room;
use autonation_client::row::ROUNDS;
use autonation_client::saves::Memory;
use autonation_client::talk::{self, Deed, If, Reply, Then};
use autonation_client::{Command, Game, Input, Panel, Start};
use autonation_sim::config::{Level, MILESTONES, NAMED_CLIENTS, Opens, SPRINTS};
use autonation_sim::{ActionKind, MachineType};
use glam::{Vec2, Vec3};

const DT: f32 = 1.0 / 30.0;

fn frame(g: &mut Game, commands: Vec<Command>) -> Hud {
    g.frame(&Input { dt: DT, commands, ..Input::default() }, &mut Memory::default());
    hud(g, false)
}

fn wait(g: &mut Game, seconds: f32) {
    for _ in 0..(seconds / DT) as usize {
        frame(g, vec![]);
    }
}

fn the(id: &str) -> Who {
    // one that is there now, of the places they have
    talk::givers().into_iter().find(|&w| talk::character(w).unwrap().id == id).expect(id)
}

fn there(g: &Game, id: &str) -> Option<Who> {
    talk::givers().into_iter().find(|&w| talk::character(w).unwrap().id == id && g.crowd.place(w, g.now(), g.deeds()).is_some())
}

/// A company that has a room with nobody in it, and cash.
fn garage() -> Game {
    let mut g = Game::new(Start::Tutorial(1));
    g.sim.queue(ActionKind::Place { ty: MachineType::ProductOwner.into(), x: 3, y: 3, dir: Some(1), model: None, tier: None });
    frame(&mut g, vec![]);
    wait(&mut g, 0.2);
    g
}

fn room(g: &Game) -> u32 {
    g.sim.state().entities.values().find_map(|e| e.as_machine()).unwrap().id
}

/// A company with so many rounds closed, which has hired somebody.
fn after(closed: usize) -> Game {
    let mut g = Game::new(Start::Tutorial(1));
    frame(&mut g, vec![Command::SkipTutorial]);
    let st = g.sim.state_mut();
    st.milestones_reached = MILESTONES.iter().take(closed).map(|m| m.index).collect();
    st.sprints.done = SPRINTS.iter().filter(|s| s.round < closed).map(|s| s.id.to_string()).collect();
    st.hired = 1;
    g
}

/// The same with everything there that the next pitch asks for.
fn ready(closed: usize) -> Game {
    let mut g = after(closed);
    let next = &MILESTONES[closed];
    // the company has noticed the round
    wait(&mut g, 0.2);
    let st = g.sim.state_mut();
    st.company.cash = 1e12;
    st.sprints.done = SPRINTS.iter().filter(|s| s.round <= closed).map(|s| s.id.to_string()).collect();
    if let Some(p) = &next.requires_product {
        st.stats.products.insert(p.kind.key().into(), p.count);
    }
    if let Some(model) = next.requires_model {
        st.unlocked_models.push(model.into());
    }
    g
}

/// Talk to somebody, and say what agrees to this.
fn agree(g: &mut Game, who: Who, deed: Deed) {
    assert!(talk::meet(g, who));
    let i = g.talking.as_ref().unwrap().replies().iter().position(|r| matches!(r.1, Then::Do(d, _) if d == deed)).unwrap_or_else(|| panic!("{deed:?} is not what they talk about: {:?}", g.talking));
    let h = frame(g, vec![Command::Answer(i)]);
    let c = h.conversation.expect("they answer");
    assert!(!c.says.contains(['{', '}']) && c.replies.len() == 1, "{c:?}");
}

fn leave(g: &mut Game) {
    frame(g, vec![Command::Close]);
    wait(g, 0.2);
}

fn offers(g: &mut Game, id: &str) -> Option<Deed> {
    let who = there(g, id)?;
    talk::topic(g, talk::character(who).unwrap()).and_then(|t| t.replies.iter().find_map(|Reply(_, then)| if let Then::Do(d, _) = then { Some(*d) } else { None }))
}

#[test]
fn the_first_one_is_hired_in_person_and_walks_to_work_with_the_player() {
    let mut g = Game::new(Start::Tutorial(1));
    frame(&mut g, vec![]);
    assert_eq!(offers(&mut g, "mr-hire"), None, "there is no room to put anybody in");
    let mut g = garage();
    let id = room(&g);
    assert!(!errands::knows(&g, Level::Junior));
    // the room's panel says where to go, and hires nobody
    g.panel = Some(Panel::Machine(id));
    let h = frame(&mut g, vec![Command::Hire(Level::Junior)]);
    assert_eq!(g.sim.state().hired, 0);
    assert!(h.machine.unwrap().people.iter().flat_map(|s| &s.buttons).all(|b| !b.enabled), "nobody can be hired from here yet");
    g.panel = None;

    let hire = the("mr-hire");
    g.player = Player::at(Vec3::new(-44.2, 0.0, 97.0), std::f32::consts::PI, 0.0);
    frame(&mut g, vec![]);
    assert!(talk::mark(&mut g, hire).is_some() && errands::newcomer(&g).is_some_and(|p| p.pos == WAITS.0), "they stand beside him");
    assert!(talk::meet(&mut g, hire));
    let c = frame(&mut g, vec![]).conversation.unwrap();
    let name = autonation_sim::staff::name_of(0);
    assert!(c.says.contains(name) && c.replies.last().is_some(), "{c:?}");
    assert!(c.replies.iter().any(|r| r.label == format!("Welcome to {}, {name}.", g.company.name)), "{c:?}");
    leave(&mut g);
    agree(&mut g, hire, Deed::Hire);
    wait(&mut g, 0.2);
    assert_eq!(g.sim.state().hired, 1);
    // the words don't change to the next one when this one is hired
    assert!(frame(&mut g, vec![]).conversation.unwrap().says.contains(name));
    leave(&mut g);
    assert!(errands::on_the_way(&g, id) && errands::knows(&g, Level::Junior));

    // home over the avenue and through the west gate: along at the player's side, never far behind, never in a wall
    let home = |g: &Game| g.sim.state().machine(id).map(|m| autonation_client::scene::footprint_centre(m.x, m.y, 2)).unwrap();
    let to = home(&g);
    let way = [Vec3::new(-44.0, 0.0, 92.0), Vec3::new(-20.0, 0.0, 92.0)];
    let mut far = 0.0f32;
    for next in way {
        while g.player.feet.distance(next) > 0.2 {
            let step = (next - g.player.feet).normalize() * 6.0 * DT;
            g.player.feet += step.clamp_length_max(g.player.feet.distance(next));
            let before = errands::newcomer(&g).unwrap().pos;
            g.player.yaw = yaw_to(g.player.feet, next);
            frame(&mut g, vec![]);
            let n = errands::newcomer(&g).expect("still with us");
            assert!(n.pos.distance(before) < 0.3, "jumped");
            assert!(!room::blocked(Vec2::new(n.pos.x, n.pos.z), n.pos.y, 0.1, g.deeds()), "walks through {}", n.pos);
            far = far.max(n.pos.distance(g.player.feet));
        }
    }
    assert!(far < 6.0, "left behind: {far}");
    wait(&mut g, 3.0);
    let gap = errands::newcomer(&g).unwrap().pos.distance(g.player.feet);
    assert!((1.0..2.5).contains(&gap), "stops behind the player: {gap}");
    // at their desk once they are there
    g.player.feet = to + Vec3::new(2.5, 0.0, 0.0);
    wait(&mut g, 5.0);
    assert!(errands::newcomer(&g).is_none() && !errands::on_the_way(&g, id));

    // from now on the panel does it
    g.sim.queue(ActionKind::Place { ty: MachineType::ProductOwner.into(), x: 7, y: 3, dir: Some(1), model: None, tier: None });
    wait(&mut g, 0.2);
    let next = g.sim.state().entities.values().filter_map(|e| e.as_machine()).map(|m| m.id).max().unwrap();
    g.panel = Some(Panel::Machine(next));
    frame(&mut g, vec![Command::Hire(Level::Junior)]);
    wait(&mut g, 0.2);
    assert_eq!(g.sim.state().hired, 2);
    assert!(errands::newcomer(&g).is_none());
}

#[test]
fn each_level_is_introduced_once() {
    for (level, opens_in) in [(Level::Intermediate, 1), (Level::Senior, 1), (Level::Staff, 3)] {
        let mut g = after(opens_in);
        for other in [Level::Intermediate, Level::Senior, Level::Staff].into_iter().filter(|o| *o != level) {
            g.sim.state_mut().tutorial.tips_seen.push(format!("card:{}", other.key()));
        }
        assert!(autonation_sim::sprints::is_open(g.sim.state(), Opens::Level(level)));
        assert!(!errands::knows(&g, level));
        agree(&mut g, the("mr-hire"), Deed::Meet(level));
        leave(&mut g);
        assert!(errands::knows(&g, level), "{level:?}");
        assert_ne!(offers(&mut g, "mr-hire"), Some(Deed::Meet(level)), "only once");
        assert_eq!(g.sim.state().hired, 1, "meeting somebody costs nothing");
    }
    // who had them before the town mattered needs no introduction
    let mut g = garage();
    g.sim.queue(ActionKind::Hire { x: 3, y: 3, level: Level::Junior });
    wait(&mut g, 0.2);
    assert!(errands::knows(&g, Level::Junior) && offers(&mut g, "mr-hire") != Some(Deed::Hire));
}

#[test]
fn every_client_gives_their_order_in_person_in_every_round_they_wait() {
    for c in NAMED_CLIENTS {
        let who = errands::speaks_for(c.id);
        for closed in 0..=ROUNDS as usize {
            let mut g = after(closed);
            g.sim.state_mut().tutorial.tips_seen.extend([Level::Intermediate, Level::Senior, Level::Staff].map(|l| format!("card:{}", l.key())));
            if closed < c.round {
                assert_ne!(offers(&mut g, who.id), Some(Deed::TakeOrder(c.id)), "{} comes later", c.id);
                continue;
            }
            // the window knows them, and sends the player to them
            frame(&mut g, vec![Command::TakeOrder(c.id)]);
            wait(&mut g, 0.2);
            assert!(g.sim.state().orders.is_empty());
            let at = there(&g, who.id).unwrap_or_else(|| panic!("{} is nowhere after round {closed}", who.id));
            let labels = errands_on_the_map(&mut g);
            assert!(labels.contains(&who.name.to_string()), "{} is not on the map: {labels:?}", who.name);
            agree(&mut g, at, Deed::TakeOrder(c.id));
            leave(&mut g);
            assert_eq!(g.sim.state().orders[0].client, c.id);
            // until it is served they are there, with something to say
            let at = there(&g, who.id).unwrap_or_else(|| panic!("{} left before it was served", who.id));
            assert!(talk::topic(&mut g, talk::character(at).unwrap()).is_some());
        }
    }
}

fn errands_on_the_map(g: &mut Game) -> Vec<String> {
    g.view = autonation_client::View::Overhead;
    let out = campus_guide::labels(g).into_iter().map(|l| l.name).collect();
    g.view = autonation_client::View::Walk;
    out
}

#[test]
fn every_round_is_closed_at_the_accelerator() {
    for closed in 0..MILESTONES.len() {
        let host = errands::host(closed as u8);
        let mut g = after(closed);
        assert_ne!(offers(&mut g, host.id), Some(Deed::Pitch), "nothing to pitch yet");
        for i in 0..2 {
            let mut g = ready(closed);
            frame(&mut g, vec![Command::Pitch]);
            wait(&mut g, 0.2);
            assert_eq!(g.sim.state().milestones_reached.len(), closed, "not from the window");
            g.panel = Some(Panel::Research);
            let h = frame(&mut g, vec![]);
            let b = &h.research.unwrap()[0].buttons[0];
            assert!(!b.enabled && b.detail.contains("Accelerator"), "{b:?}");
            g.panel = None;
            let who = there(&g, host.id).unwrap_or_else(|| panic!("{} is not in after round {closed}", host.id));
            assert!(talk::meet(&mut g, who));
            let says: Vec<usize> = g.talking.as_ref().unwrap().replies().iter().enumerate().filter(|(_, r)| matches!(r.1, Then::Do(Deed::Pitch, _))).map(|(k, _)| k).collect();
            assert_eq!(says.len(), 2, "two ways to say it after round {closed}: {:?}", g.talking);
            frame(&mut g, vec![Command::Answer(says[i])]);
            // whoever took us there finishes the sentence before the round changes the street
            wait(&mut g, 1.0);
            assert!(g.talking.is_some() && g.sim.state().milestones_reached.len() == closed);
            leave(&mut g);
            assert_eq!(g.sim.state().milestones_reached.len(), closed + 1);
        }
    }
}

/// Nobody has lines for an errand that never comes.
#[test]
fn every_errand_that_is_written_is_one_of_these() {
    let mut orders = BTreeSet::new();
    for w in CAST.iter().flat_map(|c| c.talks).flat_map(|t| t.when) {
        match w {
            If::Order(id) => assert!(NAMED_CLIENTS.iter().any(|c| c.id == *id) && orders.insert(*id), "{id}"),
            If::Introduces(level) => assert_ne!(*level, Level::Junior),
            _ => {}
        }
    }
    assert_eq!(orders.len(), NAMED_CLIENTS.len());
}

#[test]
fn without_a_town_the_windows_do_it_all() {
    let mut g = garage();
    g.in_town = false;
    let id = room(&g);
    assert_eq!(offers(&mut g, "mr-hire"), None);
    g.panel = Some(Panel::Machine(id));
    frame(&mut g, vec![Command::Hire(Level::Junior)]);
    wait(&mut g, 0.2);
    assert_eq!(g.sim.state().hired, 1);
    let mut g = ready(0);
    g.in_town = false;
    frame(&mut g, vec![Command::TakeOrder(NAMED_CLIENTS[0].id), Command::Pitch]);
    wait(&mut g, 0.2);
    assert_eq!((g.sim.state().orders.len(), g.sim.state().milestones_reached.len()), (1, 1));
}
