//! Conversations, headless: everybody can be walked up to, has something to say, and lets nobody walk through them.

use std::collections::BTreeSet;
use std::path::Path;

use autonation_client::cast::{self, CAST};
use autonation_client::crowd::{Who, yaw_to};
use autonation_client::hud::{Hud, hud};
use autonation_client::player::{Player, RADIUS};
use autonation_client::room;
use autonation_client::row::{self, FLEET, ROUNDS};
use autonation_client::saves::Memory;
use autonation_client::talk::{self, If, Talk, Then};
use autonation_client::{Command, Game, Input, Panel, Start};
use autonation_sim::JobState;
use autonation_sim::config::MILESTONES;
use autonation_sim::jobs::{JobStage, job_view};
use glam::{Vec2, Vec3};

const DT: f32 = 1.0 / 60.0;

fn frame(g: &mut Game, input: Input) -> Hud {
    g.frame(&Input { dt: DT, pointer_locked: !g.covered(), ..input }, &mut Memory::default());
    hud(g, false)
}

fn press(g: &mut Game, c: Command) -> Hud {
    frame(g, Input { commands: vec![c], ..Input::default() })
}

fn wait(g: &mut Game, seconds: f32) {
    for _ in 0..(seconds / DT) as usize {
        frame(g, Input::default());
    }
}

fn walk(g: &mut Game, seconds: f32) {
    for _ in 0..(seconds / DT) as usize {
        frame(g, Input { wish: Vec2::Y, ..Input::default() });
    }
}

/// A game with so many rounds closed.
fn after(closed: u8) -> Game {
    let mut g = Game::new(Start::Sandbox(1));
    let st = g.sim.state_mut();
    // shops wait for their round in a company's own game; in a sandbox they ask at once
    st.campaign = true;
    st.milestones_reached = MILESTONES.iter().take(closed as usize).map(|m| m.index).collect();
    // and the agency's job is taken one round after it is offered, and handed over another round later
    if closed > 3 {
        st.jobs.push(JobState { id: "agency".into(), step: 0, held: 0, delivered: vec![], signed: closed > 4, medal: None });
    }
    g
}

fn the(name: &str) -> Who {
    (0..row::people_count()).map(Who::Passer).find(|&w| talk::character(w).unwrap().id == name).expect(name)
}

fn stand_before(g: &mut Game, who: Who, metres: f32) {
    let (pos, yaw) = g.crowd.place(who, g.now(), g.deeds()).unwrap();
    let feet = pos + Vec3::new(-yaw.sin(), 0.0, -yaw.cos()) * metres;
    g.player = Player::at(feet, yaw_to(feet, pos), 0.0);
}

fn everybody() -> Vec<Who> {
    (0..row::people_count()).map(Who::Passer).collect()
}

#[test]
fn everybody_there_has_something_to_say_in_every_round() {
    let mut had = BTreeSet::new();
    for closed in 0..=ROUNDS {
        for who in everybody() {
            for met in [false, true] {
                let mut g = after(closed);
                if g.crowd.place(who, g.now(), g.deeds()).is_none() {
                    continue;
                }
                let c = talk::character(who).unwrap();
                if met {
                    g.sim.state_mut().tutorial.tips_seen.push(format!("met:{}", c.id));
                }
                let t = talk::topic(&mut g, c).unwrap_or_else(|| panic!("{} is mute with {closed} rounds closed", c.id));
                had.insert((c.id, t.says));
            }
        }
    }
    // and nothing is written that nobody ever hears, but for what waits for a job or an errand (tests/errands.rs)
    for c in CAST {
        for t in c.talks.iter().filter(|t| !t.when.iter().any(|w| matches!(w, If::Job(..) | If::Recruits | If::Introduces(_) | If::Order(_) | If::Pitch))) {
            assert!(had.contains(&(c.id, t.says)), "{} never says: {}", c.id, t.says);
        }
    }
}

#[test]
fn the_cast_is_in_order() {
    let mut ids = BTreeSet::new();
    let mut spots = BTreeSet::new();
    for c in CAST {
        assert!(ids.insert(c.id), "two are called {}", c.id);
        assert!(!c.name.is_empty() && !c.role.is_empty() && !c.role.starts_with(char::is_uppercase), "{}", c.id);
        for spot in c.at {
            assert!(spots.insert(spot), "{spot:?} is cast twice");
        }
    }
    // everybody of the street is somebody (it panics otherwise), and nobody is cast for a place that isn't there
    let there: BTreeSet<_> = (0..row::people_count()).map(row::spot).collect();
    for i in 0..row::people_count() {
        assert_eq!(cast::at(row::spot(i)).look, row::person_file(i));
    }
    assert!(spots.iter().all(|s| there.contains(*s)), "{spots:?}");
}

#[test]
fn the_words_fit_in_the_window_and_the_font() {
    fn check(id: &str, t: &'static Talk) {
        fn replies(id: &str, all: &[talk::Reply]) {
            assert!(all.len() <= 3, "{id}: more replies than number keys at hand");
            for talk::Reply(text, then) in all {
                assert!(text.len() <= 60, "{id}: {text}");
                match then {
                    Then::Say(_, more) if !more.is_empty() => replies(id, more),
                    Then::Say(says, _) | Then::End(says) | Then::Do(_, says) => {
                        assert!(!says.ends_with('?'), "{id} asks what nobody can answer: {says}");
                    }
                }
            }
        }
        replies(id, t.replies);
        assert!((1..=60).contains(&t.bye.len()) && !t.again.ends_with('?'), "{id}: {} {}", t.bye, t.again);
        assert!(!t.replies.is_empty(), "{id}: nothing to ask after: {}", t.says);
        let asks_for_numbers = |s: &str| ["{asks}", "{does}"].iter().any(|w| s.contains(w));
        let about = |w: &If| match w {
            If::Job(..) => &["{asks}", "{does}"][..],
            If::Recruits | If::Introduces(_) => &["{who}", "{price}"],
            If::Order(_) => &["{order}", "{pays}"],
            If::Pitch => &["{round}"],
            _ => &[],
        };
        let known: Vec<&str> = t.when.iter().flat_map(about).copied().chain(["{company}"]).collect();
        for words in talk::words(t).into_iter().chain([t.bye]) {
            assert_eq!(words.matches('{').count(), known.iter().map(|w| words.matches(w).count()).sum::<usize>(), "{id} doesn't know that: {words}");
        }
        assert!(!asks_for_numbers(t.says) || t.when.iter().any(|w| matches!(w, If::Job(..))), "{id}: whose numbers?");
    }
    for c in CAST {
        c.talks.iter().for_each(|t| check(c.id, t));
    }
    let font = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../game3d/assets/fonts/Barlow-Regular.ttf"));
    assert!(font.is_ok(), "the font moved: look again at which letters it has");
    for (id, words) in talk::all_words() {
        assert!(words.len() <= 260, "{id}, {} letters: {words}", words.len());
        assert!(words.is_ascii(), "{id}: {words}");
    }
}

#[test]
fn one_walks_up_to_mr_hire_talks_and_leaves() {
    let mut g = after(0);
    let hire = the("mr-hire");
    stand_before(&mut g, hire, 6.0);
    let h = frame(&mut g, Input::default());
    assert!(g.target.person.is_none() && !h.target.contains("Talk"), "too far away to talk");
    // walking into him doesn't lead through him
    walk(&mut g, 2.0);
    let (at, yaw) = g.crowd.place(hire, g.now(), g.deeds()).unwrap();
    assert!(g.player.feet.distance(at) > 0.5, "stands in him");
    stand_before(&mut g, hire, 1.5);
    let h = frame(&mut g, Input::default());
    assert_eq!(h.target, "Talk to Mr Hire, owner of Hire & Sons");
    assert!(h.keys.iter().flat_map(|k| &k.hints).any(|k| k.does == "Talk" && k.keys == ["E"]));

    let h = press(&mut g, Command::Interact);
    let c = h.conversation.expect("he talks");
    assert_eq!((c.name.as_str(), g.panel), ("Mr Hire", Some(Panel::Talk)));
    assert!(c.says.contains("Hire & Sons") && h.target.is_empty());
    assert_eq!(c.replies.iter().map(|r| r.key.as_str()).collect::<Vec<_>>(), ["1", "2", "3", "4"]);
    assert_eq!(c.replies[3].label, "Have a good day, Mr Hire.");
    // a number key answers, and he goes on from there: what can be said now is about that
    let before: Vec<_> = c.replies.iter().map(|r| r.label.clone()).collect();
    let c = press(&mut g, Command::Slot(2)).conversation.unwrap();
    assert!(c.says.contains(&g.company.name), "he heard the name: {}", c.says);
    assert!(c.replies.len() == 3 && c.replies[..2].iter().all(|r| !before.contains(&r.label)), "{c:?}");
    // meanwhile he has turned to the player, and the player to him
    wait(&mut g, 1.0);
    let turned = g.crowd.place(hire, g.now(), g.deeds()).unwrap().1;
    assert!((turned - yaw_to(at, g.player.feet)).abs() < 0.05);
    assert!((g.player.yaw - yaw_to(g.player.feet, at)).sin().abs() < 0.05);
    // goodbye
    let bye = c.replies.last().unwrap().command.clone();
    assert!(press(&mut g, bye).conversation.is_none() && g.panel.is_none() && g.talking.is_none());
    wait(&mut g, 1.0);
    assert!((g.crowd.place(hire, g.now(), g.deeds()).unwrap().1 - yaw).abs() < 1e-3, "he looks at the street again");
    // he remembers, also after a save
    let c = press(&mut g, Command::Interact).conversation.unwrap();
    assert!(c.says.starts_with("Hello again."), "{}", c.says);
    assert!(g.sim.serialize().contains("met:mr-hire"));
}

#[test]
fn a_conversation_ends_with_e_esc_another_window_or_when_they_leave() {
    let mut g = after(0);
    for end in [Command::Interact, Command::Close, Command::ToggleResearch] {
        stand_before(&mut g, the("mr-hire"), 1.5);
        frame(&mut g, Input::default());
        assert!(press(&mut g, Command::Interact).conversation.is_some());
        let h = press(&mut g, end.clone());
        assert!(h.conversation.is_none() && g.talking.is_none(), "{end:?}");
        assert_eq!(h.research.is_some(), end == Command::ToggleResearch);
        g.panel = None;
    }
    // machines take the place of the last ones who walk about
    let milo = the("stroller-milo");
    assert!(talk::meet(&mut g, milo));
    frame(&mut g, Input::default());
    g.sim.state_mut().milestones_reached = MILESTONES.iter().map(|m| m.index).collect();
    assert!(frame(&mut g, Input::default()).conversation.is_none() && g.panel.is_none());
}

#[test]
fn who_walks_stops_to_talk_and_goes_on_from_there() {
    let mut g = after(0);
    let dana = the("stroller-dana");
    let at = |g: &Game| g.crowd.place(dana, g.now(), g.deeds()).unwrap().0;
    wait(&mut g, 2.0);
    stand_before(&mut g, dana, 2.5);
    frame(&mut g, Input::default());
    assert_eq!(g.target.person, Some(dana));
    press(&mut g, Command::Interact);
    wait(&mut g, 1.0);
    let stopped = at(&g);
    wait(&mut g, 20.0);
    assert!(at(&g).distance(stopped) < 0.01, "walked off in the middle of a sentence");
    let figure = |g: &Game| g.crowd.passer(0, g.now(), g.deeds()).unwrap().figure.unwrap();
    assert!(figure(&g).joints()[0].0.y > 0.94, "stands on straight legs");
    press(&mut g, Command::Close);
    g.player.feet = Vec3::new(-37.0, 0.0, 92.0);
    // no jump to where they would have been
    let mut last = at(&g);
    for _ in 0..180 {
        frame(&mut g, Input::default());
        assert!(at(&g).distance(last) < 0.05, "jumped");
        last = at(&g);
    }
    assert!(last.distance(stopped) > 2.0, "goes on");
}

#[test]
fn those_behind_wait_and_nobody_walks_through_anybody() {
    let mut g = after(1);
    let first = the("stroller-dana");
    stand_before(&mut g, first, 2.0);
    assert!(talk::meet(&mut g, first));
    let there: Vec<Who> = everybody().into_iter().filter(|w| matches!(w, Who::Passer(i) if row::strolls(*i))).collect();
    let places = |g: &Game| there.iter().filter_map(|&w| g.crowd.place(w, g.now(), g.deeds())).map(|p| p.0).collect::<Vec<_>>();
    // long enough for everybody to come round
    for step in 0..2400 {
        g.frame(&Input { dt: 0.05, ..Input::default() }, &mut Memory::default());
        if step % 4 == 0 {
            let all = places(&g);
            for (i, a) in all.iter().enumerate() {
                assert!(all[..i].iter().all(|b| a.distance(*b) > 0.5), "two in one place after {} s", step as f32 * 0.05);
            }
        }
    }
    let queue = places(&g).iter().filter(|p| p.distance(g.player.feet) < 12.0).count();
    assert!(queue >= 5, "a queue forms: {queue}");
}

#[test]
fn robots_and_people_stop_for_who_stands_in_their_way() {
    let mut g = after(5);
    let on_the_way: Vec<Who> = (0..FLEET.len()).map(Who::Machine).chain([the("stroller-dana")]).collect();
    for who in on_the_way {
        wait(&mut g, 1.0);
        // where it will be in three seconds
        let (feet, _) = g.crowd.place(who, g.now() + 3.0, g.deeds()).unwrap();
        g.player = Player::at(feet, 0.0, 0.0);
        wait(&mut g, 6.0);
        let (at, _) = g.crowd.place(who, g.now(), g.deeds()).unwrap();
        let apart = Vec2::new(at.x - feet.x, at.z - feet.z).length();
        assert!((0.5..2.5).contains(&apart), "{who:?} is {apart} m away");
        assert!(g.player.feet.distance(feet) < 0.3, "{who:?} pushed the player");
        // and one doesn't walk through it either
        g.player.yaw = yaw_to(g.player.feet, at);
        walk(&mut g, 1.0);
        let (at, _) = g.crowd.place(who, g.now(), g.deeds()).unwrap();
        assert!(Vec2::new(at.x - g.player.feet.x, at.z - g.player.feet.z).length() > 0.5, "{who:?} is walked through");
        g.player.feet = Vec3::new(-37.0, 0.0, 92.0);
    }
}

/// From where the player can stand: is there a place near this person from which the crosshair finds them?
#[test]
fn everybody_can_be_walked_up_to() {
    for closed in 0..=ROUNDS {
        let mut g = after(closed);
        let deeds = g.deeds();
        let mut out_of_reach = Vec::new();
        for who in everybody() {
            let Some((pos, _)) = g.crowd.place(who, g.now(), deeds) else { continue };
            let found = (0..32 * 8).any(|k| {
                let (a, r) = ((k % 32) as f32 / 32.0 * std::f32::consts::TAU, 0.8 + 0.6 * (k / 32) as f32);
                let feet = pos + Vec3::new(a.sin(), 0.0, a.cos()) * r;
                let feet = feet.with_y(0.0);
                let at = Vec2::new(feet.x, feet.z);
                if room::blocked(at, 0.0, RADIUS, deeds) || !room::within(at, RADIUS) {
                    return false;
                }
                g.player = Player::at(feet, yaw_to(feet, pos), 0.0);
                frame(&mut g, Input::default());
                g.target.person == Some(who)
            });
            if !found {
                out_of_reach.push(talk::character(who).unwrap().id);
            }
        }
        assert!(out_of_reach.is_empty(), "{closed} rounds closed: {out_of_reach:?}");
    }
}

#[test]
fn people_in_the_shops_are_heard_at_the_window_and_not_across_the_street() {
    let mut g = after(0);
    // the baker is behind the glass
    let baker = the("baker");
    let (pos, yaw) = g.crowd.place(baker, g.now(), g.deeds()).unwrap();
    let out = Vec3::new(-yaw.sin(), 0.0, -yaw.cos()).round();
    for (from, heard) in [(pos + out * 2.9, true), (pos + out * 5.6, false)] {
        g.player = Player::at(from.with_y(0.0), yaw_to(from, pos), 0.0);
        frame(&mut g, Input::default());
        assert_eq!(g.target.person == Some(baker), heard, "from {from}");
    }
}

#[test]
fn by_touch_a_tap_talks_and_the_replies_have_no_keys() {
    let mut g = after(0);
    g.touch = true;
    let hire = the("mr-hire");
    stand_before(&mut g, hire, 1.5);
    frame(&mut g, Input::default());
    assert_eq!(g.target.person, Some(hire));
    let h = frame(&mut g, Input { primary_pressed: true, ..Input::default() });
    let c = h.conversation.expect("a tap talks");
    assert!(c.replies.iter().all(|r| r.key.is_empty()));
}

/// Say the reply that starts like this.
fn say(g: &mut Game, words: &str) -> Hud {
    let c = hud(g, false).conversation.expect("a conversation");
    let reply = c.replies.iter().find(|r| r.label.starts_with(words)).unwrap_or_else(|| panic!("no '{words}' in {c:?}"));
    press(g, reply.command.clone())
}

fn says(h: Hud) -> String {
    h.conversation.expect("a conversation").says
}

#[test]
fn who_has_something_to_agree_on_wears_a_mark() {
    let hire = the("mr-hire");
    assert!(talk::givers().contains(&hire));
    let marked = |g: &mut Game| {
        stand_before(g, hire, 4.0);
        frame(g, Input::default());
        talk::mark(g, hire).is_some()
    };
    assert!(!marked(&mut after(2)), "nothing to offer yet");
    let mut g = after(3);
    assert!(marked(&mut g), "a job to give");
    // over his head, turned to the player, and larger from far away
    let (m, at) = (talk::mark(&mut g, hire).unwrap(), g.crowd.place(hire, g.now(), g.deeds()).unwrap().0);
    assert!((1.8..2.1).contains(&(m.pos.y - at.y)) && (m.yaw - yaw_to(at, g.player.feet)).sin().abs() < 0.05, "{m:?}");
    g.player.feet = Vec3::new(-8.0, 0.0, 92.0);
    assert!(talk::mark(&mut g, hire).unwrap().scale > 2.0 * m.scale);
    // not while they talk, but again if nothing was agreed
    stand_before(&mut g, hire, 1.5);
    frame(&mut g, Input::default());
    press(&mut g, Command::Interact);
    assert!(talk::mark(&mut g, hire).is_none());
    press(&mut g, Command::Close);
    assert!(marked(&mut g));
    // at work there is nothing to agree on, until it is time to sign
    press(&mut g, Command::Interact);
    stand_before(&mut g, hire, 1.5);
    frame(&mut g, Input::default());
    press(&mut g, Command::Interact);
    say(&mut g, "All right, I'll do it.");
    wait(&mut g, 0.2);
    press(&mut g, Command::Close);
    assert!(!marked(&mut g), "the job is taken");
    g.sim.state_mut().jobs[0].step = 3;
    assert!(marked(&mut g), "ready to sign");
    g.sim.state_mut().jobs[0].signed = true;
    assert!(!marked(&mut g), "all is done");
}

#[test]
fn mr_hire_offers_his_job_follows_it_and_signs() {
    let stage = |g: &mut Game| job_view(g.sim.world(), "agency").unwrap().stage;
    // where there are no back rooms, as on the web: not a word about a job
    let mut g = after(3);
    g.back_rooms = false;
    stand_before(&mut g, the("mr-hire"), 1.5);
    frame(&mut g, Input::default());
    assert!(!says(press(&mut g, Command::Interact)).contains("Could you build something"));

    let mut g = after(3);
    g.back_rooms = true;
    stand_before(&mut g, the("mr-hire"), 1.5);
    frame(&mut g, Input::default());
    // he offers it the first time they talk
    assert_eq!(stage(&mut g), JobStage::Offered);
    let c = press(&mut g, Command::Interact).conversation.unwrap();
    assert!(c.says.contains("Could you build something") && c.replies.iter().any(|r| r.label == "All right, I'll do it."), "{c:?}");
    let asks = job_view(g.sim.world(), "agency").unwrap().asks;
    assert!(says(say(&mut g, "What do you need, exactly?")).contains(&asks), "he says what he wants in the sim's numbers");
    // leaving without an answer agrees to nothing
    press(&mut g, Command::Interact);
    frame(&mut g, Input::default());
    assert_eq!(stage(&mut g), JobStage::Offered);
    press(&mut g, Command::Interact);
    say(&mut g, "What do you need, exactly?");
    say(&mut g, "All right, I'll do it.");
    wait(&mut g, 0.2);
    assert_eq!(stage(&mut g), JobStage::Underway);
    press(&mut g, Command::Interact);

    // each step of the brief has its own talk, and he reads the meter aloud
    for (step, opens) in ["There you are", "The speed is fine", "The shipyard is happy"].into_iter().enumerate() {
        g.sim.state_mut().jobs[0].step = step;
        frame(&mut g, Input::default());
        let h = press(&mut g, Command::Interact);
        assert!(says(h).starts_with(opens), "step {step}");
        assert!(says(say(&mut g, "How am I doing?")).contains("Nothing has arrived yet"));
        press(&mut g, Command::Interact);
    }

    g.sim.state_mut().jobs[0].step = 3;
    frame(&mut g, Input::default());
    assert_eq!(stage(&mut g), JobStage::Ready);
    press(&mut g, Command::Interact);
    say(&mut g, "Let's sign.");
    wait(&mut g, 0.2);
    assert_eq!(stage(&mut g), JobStage::Done);
    press(&mut g, Command::Interact);
    assert!(says(press(&mut g, Command::Interact)).contains("Museum of Jobs"));
}

#[test]
fn a_talk_that_came_to_its_end_is_not_had_twice() {
    let mut g = after(0);
    let dee = the("cafe-owner");
    let open = |g: &mut Game| {
        assert!(talk::meet(g, dee));
        frame(g, Input::default()).conversation.unwrap()
    };
    let first = open(&mut g);
    // a question comes back to what else can be said, without itself
    let asked = first.replies[1].label.clone();
    let c = say(&mut g, &asked).conversation.unwrap();
    assert!(c.replies.len() == first.replies.len() - 1 && c.replies.iter().all(|r| r.label != asked), "{c:?}");
    // left in the middle of it, one can begin again
    press(&mut g, Command::Close);
    assert_eq!(open(&mut g), first);
    // after Dee's last word one can only go
    say(&mut g, "Just a coffee, please.");
    let c = say(&mut g, "I'm just passing through.").conversation.unwrap();
    assert!(c.replies.len() == 1 && c.replies[0].label.starts_with("Thanks, Dee"), "{c:?}");
    say(&mut g, "Thanks, Dee");
    wait(&mut g, 0.2);
    let c = open(&mut g);
    assert!(c.says != first.says && c.replies.len() == 1, "{c:?}");
    // the next round there is something new to talk about
    g.sim.state_mut().milestones_reached.push(MILESTONES[0].index);
    assert!(open(&mut g).replies.len() > 1);
}
