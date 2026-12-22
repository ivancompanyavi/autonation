//! What the HUD says and which icons it uses, headless.

use autonation_client::saves::Memory;
use autonation_client::capture::{INTERFACES, Params, start};
use autonation_client::hud::{Hud, Tone, hud, ui_scale};
use autonation_client::icons::Icon;
use autonation_client::{Command, Game, Input, Panel, Start, View};
use autonation_sim::config::milestone;
use autonation_sim::tutorial::all_types;
use autonation_sim::{EntityType, ItemKind, MachineType};

fn run(g: &mut Game, dt: f32, commands: Vec<Command>) {
    g.frame(&Input { dt, pointer_locked: true, commands, ..Input::default() }, &mut Memory::default());
}

fn keys(h: &Hud) -> Vec<&'static str> {
    h.keys.iter().flat_map(|k| &k.hints).flat_map(|k| k.keys.clone()).collect()
}

#[test]
fn every_icon_has_a_picture() {
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../game3d/assets");
    let all = Icon::all();
    for ty in all_types() {
        assert!(all.contains(&Icon::Type(ty)), "{ty:?}");
    }
    for t in MachineType::ALL {
        assert!(all.contains(&Icon::Type(t.into())), "{:?} has a panel, so it needs its icon", t);
    }
    let mut files: Vec<_> = all.iter().map(|i| i.file()).collect();
    for f in &files {
        let png = std::fs::read(assets.join(f)).unwrap_or_else(|e| panic!("{f}: {e}"));
        assert!(png.starts_with(b"\x89PNG"), "{f}");
    }
    files.sort();
    files.dedup();
    assert_eq!(files.len(), all.len(), "two icons share a picture");
}

#[test]
fn the_interface_takes_the_same_share_of_every_desktop_screen() {
    let share = |w: f32, h: f32| ui_scale(w, h, false) / h;
    assert!((share(1920.0, 1080.0) - share(2560.0, 1440.0)).abs() < 1e-6);
    // an ultrawide screen is not taller, a phone still has readable text
    assert_eq!(ui_scale(3440.0, 1440.0, false), ui_scale(2560.0, 1440.0, false));
    assert_eq!(ui_scale(844.0, 390.0, true), 0.6);
    assert_eq!(ui_scale(2560.0, 1600.0, true), 1.0);
}

#[test]
fn the_top_bar_shows_the_company_and_the_next_pitch() {
    let mut g = Game::new(Start::Tutorial(1));
    let top = hud(&mut g, false).top;
    assert_eq!((top.round.as_str(), top.clock.as_str(), top.speed.as_str()), ("Garage", "0:00", "1x"));
    let labels: Vec<_> = top.stats.iter().map(|s| s.label).collect();
    assert_eq!(labels, ["Valuation", "Cash", "Shipped", "People"], "no model before there is a server to run it");
    let goal = top.goal.unwrap();
    assert!(goal.label.contains("Seed") && goal.price.contains(" / $"), "{goal:?}");
    assert!((0.0..=1.0).contains(&goal.saved.unwrap()));
    run(&mut g, 0.0, vec![Command::Pause]);
    let top = hud(&mut g, false).top;
    assert!(top.paused && top.speed == "Paused");
    // a sandbox has no bank, but it does have servers
    let top = hud(&mut Game::new(Start::Sandbox(1)), false).top;
    assert!(top.stats.iter().all(|s| s.label != "Cash") && top.stats.iter().any(|s| s.label == "Model"));
    assert!(top.goal.is_none_or(|g| g.saved.is_none()));
}

/// A new company with `features` shipped and `cash` in the bank.
fn company(features: u64, cash: f64) -> Game {
    let mut g = Game::new(Start::Tutorial(1));
    let st = g.sim.state_mut();
    st.stats.products.insert("feature".into(), features);
    st.company.cash = cash;
    g
}

#[test]
fn the_top_bar_and_the_research_window_show_what_the_pitch_wants_shipped() {
    let mut g = company(7, 1e9);
    let product = hud(&mut g, false).top.goal.unwrap().product.expect("Seed wants features");
    assert_eq!((product.what.as_str(), product.amount.as_str()), ("Features shipped this round", format!("7 / {}", milestone(1).unwrap().requires_product.unwrap().count).as_str()));
    assert_eq!(product.icon, Icon::Item(ItemKind::Feature));
    assert!(!product.met());

    g.panel = Some(Panel::Research);
    let sections = hud(&mut g, false).research.unwrap();
    let pitch = &sections[0].buttons[0];
    assert!(!pitch.enabled, "cash alone does not close a round");
    assert_eq!(pitch.needs.iter().map(|n| n.met()).collect::<Vec<_>>(), [true, false], "{:?}", pitch.needs);
    let products = sections.iter().find(|s| s.title == "Products").unwrap();
    assert_eq!(products.buttons[0].label, "Features");
    assert!(products.buttons[0].badge.starts_with("sells for $") && products.buttons[0].detail.starts_with("7 shipped"));

    let mut g = company(milestone(1).unwrap().requires_product.unwrap().count, 1e9);
    g.panel = Some(Panel::Research);
    let sections = hud(&mut g, false).research.unwrap();
    assert!(sections[0].buttons[0].enabled && sections[0].buttons[0].needs.iter().all(|n| n.met()));
}

#[test]
fn the_keys_follow_what_the_player_is_doing() {
    let mut g = Game::new(Start::Sandbox(1));
    let now = |g: &mut Game| keys(&hud(g, false));
    assert!(now(&mut g).contains(&"Q") && !now(&mut g).contains(&"Right click"));
    run(&mut g, 0.0, vec![Command::Hold(EntityType::Belt)]);
    assert!(now(&mut g).contains(&"Right click"));
    run(&mut g, 0.0, vec![Command::ToggleDismantle]);
    assert!(now(&mut g).contains(&"F"));
    run(&mut g, 0.0, vec![Command::ToggleDismantle, Command::ToggleKeys]);
    // every key is on the full list
    let all = now(&mut g);
    for k in ["Q", "R", "F", "Z", "E", "U", "T", "Y", "J", "Tab", "P", "K", "L", "M", "H", "N", "[", "]", "Space", "Shift"] {
        assert!(all.contains(&k), "{k}");
    }
    run(&mut g, 0.0, vec![Command::ToggleKeys, Command::ToggleResearch]);
    assert_eq!(now(&mut g), ["Tab"]);
    // the on-screen buttons say what they do
    run(&mut g, 0.0, vec![Command::Close]);
    g.touch = true;
    assert!(now(&mut g).is_empty());
}

#[test]
fn onboarding_is_a_note_and_the_log_does_not_repeat_it() {
    let mut g = Game::new(Start::Tutorial(1));
    run(&mut g, 0.25, vec![]);
    let h = hud(&mut g, false);
    let n = h.note.unwrap();
    assert_eq!(n.step.map(|s| s.0), Some(1));
    assert!(n.text.contains("university") && n.speaker == "onboarding.exe" && !n.says.is_empty());
    assert!(h.log.iter().all(|l| l.text != n.says));
}

#[test]
fn a_remark_of_the_narrator_shows_for_a_while_then_stays_in_the_log() {
    let mut g = Game::new(Start::Tutorial(1));
    run(&mut g, 0.05, vec![Command::SkipTutorial]);
    run(&mut g, 0.05, vec![]);
    let h = hud(&mut g, false);
    let n = h.note.expect("it comments on skipping");
    assert!(!n.speaker.is_empty() && !n.says.is_empty() && n.step.is_none());
    assert!(h.log.iter().all(|l| l.speaker.is_empty()));
    for _ in 0..80 {
        run(&mut g, 0.25, vec![Command::Pause]);
    }
    let h = hud(&mut g, false);
    assert!(h.note.is_none_or(|n| n.speaker.is_empty()));
    assert!(h.log.iter().any(|l| l.text == g.log.iter().rev().find(|e| e.speaker.is_some()).unwrap().text));
}

#[test]
fn what_costs_too_much_says_so() {
    let mut g = Game::new(Start::Tutorial(1));
    let slots = hud(&mut g, false).hotbar;
    let university = slots.iter().find(|s| s.name == "University").unwrap();
    assert!(university.affordable && university.icon == Some(Icon::Type(EntityType::Machine(MachineType::University))));
    let mut broke = Game::with_sim({
        let mut save: serde_json::Value = serde_json::from_str(&g.sim.serialize()).unwrap();
        save["company"]["cash"] = 0.into();
        autonation_sim::Sim::deserialize(&save.to_string()).unwrap()
    });
    let h = hud(&mut broke, false);
    assert!(h.hotbar.iter().filter(|s| !s.price.is_empty()).all(|s| !s.affordable));
    broke.panel = Some(Panel::Research);
    let sections = hud(&mut broke, false).research.unwrap();
    let pitch = &sections[0].buttons[0];
    assert!(pitch.label.starts_with("Pitch") && !pitch.enabled && pitch.badge_tone == Tone::Bad, "{pitch:?}");
}

#[test]
fn screenshots_can_show_each_part_of_the_interface() {
    for ui in INTERFACES {
        let p = Params::read(|k| match k {
            "capture" => Some("garage-sign".into()),
            "ui" => Some(ui.into()),
            "ticks" => Some("200".into()),
            _ => None,
        });
        assert!(!p.recording());
        let mut g = start(&p);
        run(&mut g, 0.05, vec![]);
        assert_eq!(g.view, View::Walk);
        let h = hud(&mut g, p.recording());
        let menu = ["title", "pause", "new", "save", "load", "name"].contains(&ui);
        assert_eq!(h.menu.is_some(), menu, "{ui}");
        if menu {
            continue;
        }
        assert!(!h.hotbar.is_empty());
        let open = (h.build_menu.is_some(), h.machine.is_some(), h.research.is_some());
        assert_eq!(open, (ui == "build", ui == "machine", ui == "research"), "{ui}");
        assert_eq!(g.hand.is_some(), ui == "hand" || ui == "run");
        assert_eq!(g.run_from.is_some(), ui == "run");
    }
}

#[test]
fn the_research_window_turns_the_sound_off_and_down() {
    let mut g = Game::new(Start::Sandbox(1));
    run(&mut g, 0.0, vec![Command::ToggleResearch]);
    let sounds = |g: &mut Game| hud(g, false).research.unwrap().into_iter().find(|s| s.title == "Sound").unwrap().buttons;
    let before = sounds(&mut g)[0].badge.clone();
    let softer = sounds(&mut g)[1].command.clone();
    run(&mut g, 0.0, vec![softer]);
    assert_ne!(sounds(&mut g)[0].badge, before);
    let mute = sounds(&mut g)[0].command.clone();
    run(&mut g, 0.0, vec![mute]);
    assert!(g.sound.settings.muted);
    assert_eq!((sounds(&mut g)[0].label.as_str(), sounds(&mut g)[0].badge.as_str()), ("Turn sound on", "Sound off"));
}

#[test]
fn after_the_ipo_the_research_window_shows_the_leaderboard_and_the_next_quirk() {
    let mut g = Game::new(Start::AfterIpo);
    let section = |g: &mut Game, title: &str| hud(g, false).research.unwrap().into_iter().find(|s| s.title == title).unwrap_or_else(|| panic!("no {title}"));
    run(&mut g, 0.0, vec![Command::ToggleResearch]);
    let next = section(&mut g, "Funding and models").buttons.remove(0);
    assert_eq!(next.label, "Train model 7.0");
    assert!(next.detail.starts_with("Lazy: it leaves") && next.detail.contains("A Finisher agent makes up for it."), "{}", next.detail);

    // half a minute at full speed: on its way to a score
    let mut on_trial = false;
    for _ in 0..600 {
        g.sim.run(20);
        let bests = section(&mut g, "Personal bests").buttons;
        on_trial |= bests[0].label == "Model 6.0 is taking the test" && bests[0].progress.is_some_and(|p| p > 0.3);
        if bests[0].label == "Model 6.0" {
            break;
        }
    }
    assert!(on_trial, "never said that the model is taking the test");
    let bests = section(&mut g, "Personal bests").buttons;
    assert_eq!(bests[0].label, "Model 6.0");
    let board = section(&mut g, "Benchmark leaderboard").buttons;
    let ours: Vec<_> = board.iter().filter(|b| b.label.ends_with("Us, with model 6.0")).collect();
    assert_eq!(ours.len(), 1);
    assert_eq!(ours[0].badge, bests[0].badge);
    // the top bar has room for the newest model and the score, not for every model
    let top = hud(&mut g, false).top;
    let stat = |label: &str| top.stats.iter().find(|s| s.label == label).unwrap();
    assert_eq!((stat("Model").value.as_str(), stat("Model").note.as_str()), ("6.0", "and 5 older"));
    assert_eq!(format!("{} points", stat("Benchmark").value), bests[0].badge);
}

#[test]
fn what_a_quirk_did_to_an_item_shows_on_the_belt() {
    use autonation_client::models::Look;
    let mut g = Game::new(Start::AfterIpo);
    let mut seen = Vec::new();
    // out of step with the machines, whose items cross a short belt in less than a second
    for _ in 0..900 {
        g.sim.run(7);
        seen.extend(autonation_client::scene::items(&g.sim, 0.0).into_iter().map(|i| i.look));
    }
    for look in [Look::Signed, Look::Overbuilt, Look::Plain] {
        assert!(seen.contains(&look), "{look:?}");
    }
}
