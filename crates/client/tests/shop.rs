//! The back room of the employment agency, headless: the brief, what the cards and panels explain, the shop's own
//! hotbar and the meter on the wall.

use autonation_client::game::View;
use autonation_client::hud::{Hud, Weight, hud};
use autonation_client::machine_panel::READS_WITH;
use autonation_client::room::When;
use autonation_client::saves::Memory;
use autonation_client::shop::{self, METER, Reading};
use autonation_client::{Command, Game, Input, Panel, Start};
use autonation_sim::config::{TICKS_PER_MINUTE, building, job};
use autonation_sim::jobs::job_view;
use autonation_sim::{EntityType, MachineType};

const JOB: &str = "agency";

fn frame(g: &mut Game, commands: Vec<Command>) -> Hud {
    g.frame(&Input { dt: 0.05, pointer_locked: true, commands, ..Input::default() }, &mut Memory::default());
    hud(g, false)
}

fn minutes(g: &mut Game, n: u32) {
    g.sim.run(n * TICKS_PER_MINUTE);
}

fn machine(g: &Game, ty: MachineType) -> u32 {
    g.sim.state().entities.values().filter_map(|e| e.as_machine()).find(|m| m.ty == ty).unwrap().id
}

/// Every card that comes up while each is read and put away.
fn cards(g: &mut Game) -> Vec<String> {
    let mut titles = Vec::new();
    for _ in 0..8 {
        // the guide looks four times a second
        for _ in 0..6 {
            frame(g, vec![]);
        }
        let Some(n) = hud(g, false).note else { break };
        titles.push(n.title);
        frame(g, vec![Command::GotIt]);
        frame(g, vec![]);
    }
    titles
}

#[test]
fn the_brief_says_what_is_asked_and_who_pays() {
    let mut g = Game::new(Start::Agency);
    let o = frame(&mut g, vec![]).objectives.expect("a brief");
    let v = job_view(g.sim.world(), JOB).unwrap();
    assert_eq!((o.round.as_str(), o.done, o.total), ("Hire & Sons", 0, 3));
    assert!(o.lines[0].text.contains(&v.asks), "{o:?}");
    assert!(o.facts.iter().any(|(what, much)| what.contains("money") && much == "$0 of $4,200 spent"), "{:?}", o.facts);
    // outside it is the company's business again
    g.player.feet.z -= 20.0;
    assert!(frame(&mut g, vec![]).objectives.is_none_or(|o| o.round != "Hire & Sons"));
}

#[test]
fn a_finished_line_says_whom_to_see() {
    let mut g = Game::new(Start::AgencyLine);
    minutes(&mut g, 12);
    let o = frame(&mut g, vec![]).objectives.unwrap();
    assert!(o.lines.last().unwrap().text.contains("Mr Hire"), "{o:?}");
    assert!(o.facts.iter().any(|(what, _)| what == "Medal"), "{o:?}");
}

#[test]
fn a_shop_has_its_own_hotbar_and_menu() {
    let mut g = Game::new(Start::Agency);
    let bar = g.hotbar();
    assert!(bar.contains(&Some(MachineType::ScreeningBot.into())) && bar.contains(&Some(EntityType::Belt)));
    assert!(!bar.contains(&Some(MachineType::Trash.into())));
    let menu = frame(&mut g, vec![Command::ToggleBuildMenu]).build_menu.unwrap();
    let offered: Vec<_> = menu.columns.iter().flat_map(|c| &c.entries).collect();
    assert_eq!(offered.len(), job(JOB).unwrap().machines.len() + 3);
    assert!(offered.iter().all(|e| e.unlocked && e.affordable), "{offered:?}");
    // the keys that rearrange the campus's hotbar leave it alone
    frame(&mut g, vec![Command::Hover(MachineType::Shredder.into()), Command::Slot(1)]);
    frame(&mut g, vec![Command::Close]);
    g.player.feet.z -= 20.0;
    assert!(g.hotbar().iter().flatten().all(|&ty| !shop::small(ty)), "{:?}", g.hotbar());
    let menu = frame(&mut g, vec![Command::ToggleBuildMenu]).build_menu.unwrap();
    assert!(menu.columns.iter().flat_map(|c| &c.entries).all(|e| !shop::small(e.ty)));
}

#[test]
fn the_cards_explain_fabricated_doubted_and_the_phone() {
    let mut g = Game::new(Start::Agency);
    assert_eq!(cards(&mut g), ["New: the back room"]);
    let mut g = Game::new(Start::AgencyLine);
    minutes(&mut g, 1);
    g.sim.state_mut().jobs[0].step = 1;
    assert_eq!(cards(&mut g), ["New: the back room", "Fabricated applications", "Doubted is not fabricated"]);
    g.sim.state_mut().jobs[0].step = 2;
    assert_eq!(cards(&mut g), ["The phone is never wrong"]);
}

#[test]
fn a_bot_on_the_model_that_forges_is_found_out_and_can_be_changed() {
    let mut g = Game::new(Start::AgencyLine);
    let bot = machine(&g, MachineType::ScreeningBot);
    let newest = g.sim.newest_model();
    g.sim.state_mut().machine_mut(bot).unwrap().model = Some(newest.clone());
    let titles = cards(&mut g);
    assert!(titles.contains(&"This bot trusts everybody".to_string()), "{titles:?}");
    g.panel = Some(Panel::Machine(bot));
    let p = frame(&mut g, vec![]).machine.unwrap();
    assert!(p.summary.contains("excellent"), "{}", p.summary);
    let choice = p.choice.unwrap();
    assert_eq!(choice.title, READS_WITH);
    let chosen: Vec<_> = choice.buttons.iter().filter(|b| b.weight == Weight::Primary).collect();
    assert!(chosen.len() == 1 && chosen[0].label.ends_with(&newest) && chosen[0].detail.contains("Trusts them all"), "{chosen:?}");
    let older = choice.buttons.iter().find(|b| b.weight != Weight::Primary).unwrap().command.clone();
    frame(&mut g, vec![older]);
    let p = frame(&mut g, vec![]).machine.unwrap();
    assert!(p.summary.contains("doubts every one"), "{}", p.summary);
    // it says why it stopped somebody
    minutes(&mut g, 2);
    let p = frame(&mut g, vec![]).machine.unwrap();
    assert!(p.facts.iter().any(|(_, much)| much.starts_with("Doubted: ")), "{:?}", p.facts);
}

#[test]
fn everything_in_the_room_has_a_panel() {
    let mut g = Game::new(Start::AgencyLine);
    minutes(&mut g, 1);
    let ids: Vec<(u32, MachineType)> = g.sim.state().entities.values().filter_map(|e| e.as_machine()).filter(|m| building(m.ty).small).map(|m| (m.id, m.ty)).collect();
    assert!(ids.len() > 8);
    for (id, ty) in ids {
        g.panel = Some(Panel::Machine(id));
        let p = frame(&mut g, vec![]).machine.unwrap();
        assert!(p.title == building(ty).name && !p.status.is_empty(), "{p:?}");
    }
}

/// The lights of the meter that are on.
fn lit(g: &mut Game, what: &str) -> usize {
    let (room, _) = shop::meters()[0];
    let now: Option<Reading> = shop::reading(g, room);
    parts().iter().filter(|n| n.starts_with(what) && shop::meter_pose(n, now.as_ref()).shown).count()
}

fn parts() -> Vec<String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../game3d/assets").join(METER);
    let gltf: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    gltf["nodes"].as_array().unwrap().iter().filter_map(|n| n["name"].as_str()).filter(|n| n.starts_with("move_")).map(str::to_string).collect()
}

#[test]
fn the_meter_shows_the_last_people_and_who_was_nobody() {
    assert_eq!(parts().len(), 61);
    let mut g = Game::new(Start::AgencyLine);
    minutes(&mut g, 5);
    let v = job_view(g.sim.world(), JOB).unwrap();
    assert_eq!(lit(&mut g, "move_real") + lit(&mut g, "move_nobody"), v.recent.len().min(20));
    assert_eq!(lit(&mut g, "move_bars") + lit(&mut g, "move_enough"), v.rate as usize);
    assert_eq!(lit(&mut g, "move_nobody"), 0, "this line lets nobody through who isn't");
    // it is dark until the job is taken
    let mut g = Game::new(Start::Sandbox(1));
    assert_eq!(lit(&mut g, "move"), 0);
}

#[test]
fn the_shop_changes_hands_when_it_is_signed_and_not_with_the_rounds() {
    let mut g = Game::new(Start::Sandbox(1));
    let tenant = |g: &Game| (0..3).find(|&n| g.deeds().holds(When::Tenant(JOB, n))).unwrap();
    g.sim.state_mut().milestones_reached = vec![1, 2, 3, 4, 5];
    assert_eq!(tenant(&g), 0);
    let mut g = Game::new(Start::AgencyLine);
    assert_eq!(tenant(&g), 1);
    g.sim.state_mut().jobs[0].signed = true;
    assert_eq!(tenant(&g), 2);
}

#[test]
fn a_shop_that_asks_is_announced_and_on_the_map() {
    let mut g = Game::new(Start::Agency);
    g.sim.state_mut().jobs.clear();
    g.player.feet.x += 120.0; // on the campus
    let card = "Somebody in town is asking for you".to_string();
    assert_eq!(cards(&mut g).iter().filter(|t| **t == card).count(), 1);
    assert!(!cards(&mut g).contains(&card), "it is said once");
    let label = |g: &mut Game| {
        g.view = View::Overhead;
        g.overhead.focus.y = 0.0;
        hud(g, false).areas.into_iter().find(|a| a.name == "Hire & Sons")
    };
    assert_eq!(label(&mut g).unwrap().detail, "Mr Hire has a job for you");
    let mut g = Game::new(Start::Agency);
    assert!(label(&mut g).unwrap().detail.starts_with("Step 1 of 3"));
    // nobody asks before the round closes
    g.sim.state_mut().jobs.clear();
    g.sim.state_mut().milestones_reached = vec![1, 2];
    assert!(label(&mut g).is_none());
    g.view = View::Walk;
    assert!(!cards(&mut g).contains(&card));
}
