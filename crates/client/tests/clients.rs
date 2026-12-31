//! The Clients window: orders, the recipes that clients teach, and the founder's gear.

use autonation_client::gear::{Gear, owns};
use autonation_client::hud::{Button, Hud, Section, hud};
use autonation_client::saves::Memory;
use autonation_client::{Command, Game, Input, Panel, Start, lobby};
use autonation_sim::config::{GEAR, NAMED_CLIENTS};

fn press(g: &mut Game, c: Command) -> Hud {
    g.frame(&Input { dt: 0.05, pointer_locked: true, commands: vec![c], ..Input::default() }, &mut Memory::default());
    hud(g, false)
}

/// A company in the Garage, past the onboarding.
fn company() -> Game {
    let mut g = Game::new(Start::Tutorial(1));
    press(&mut g, Command::SkipTutorial);
    g
}

fn sections(h: &Hud) -> &[Section] {
    &h.list.as_ref().expect("a window is open").1
}

fn button(h: &Hud, label: &str) -> Button {
    let all: Vec<&Button> = sections(h).iter().flat_map(|s| &s.buttons).collect();
    all.iter().find(|b| b.label == label).map(|b| (*b).clone()).unwrap_or_else(|| panic!("{label} is not in {:?}", all.iter().map(|b| &b.label).collect::<Vec<_>>()))
}

#[test]
fn an_order_is_taken_served_and_teaches_a_recipe() {
    let mut g = company();
    let first = &NAMED_CLIENTS[0];
    // with a street to walk in, the client says it in person: tests/errands.rs
    g.in_town = false;
    let h = press(&mut g, Command::ToggleClients);
    assert_eq!(g.panel, Some(Panel::Clients));
    let order = button(&h, first.name);
    assert!(order.enabled && order.detail.contains(first.asks), "{order:?}");
    assert!(sections(&h).iter().flat_map(|s| &s.buttons).all(|b| b.label != NAMED_CLIENTS[1].name), "those who come later stay a surprise");
    let h = press(&mut g, order.command);
    let under_way = button(&h, first.name);
    assert!(!under_way.enabled && under_way.progress == Some(0.0) && under_way.badge == "0 of 8", "{under_way:?}");
    assert!(!lobby::reading(&mut g).served[0]);

    g.sim.state_mut().orders[0].done = true;
    assert_eq!(lobby::reading(&mut g).served.iter().filter(|s| **s).count(), 1);
    let h = press(&mut g, Command::ToggleClients);
    assert!(h.list.is_none());
    let h = press(&mut g, Command::ToggleClients);
    let teach = &sections(&h)[0];
    assert!(teach.title.contains(first.name) && teach.buttons.len() == 2, "{teach:?}");
    let h = press(&mut g, teach.buttons[1].command.clone());
    assert_eq!(g.sim.state().orders[0].learned.as_deref(), Some(first.recipes[1].1));
    assert!(button(&h, first.name).detail.contains("Taught us"));
}

#[test]
fn a_card_says_what_waits_there_and_goes_once_it_was_read() {
    let mut g = company();
    let mut tips = Vec::new();
    for _ in 0..400 {
        g.frame(&Input { dt: 0.05, pointer_locked: true, ..Input::default() }, &mut Memory::default());
        if let Some(n) = hud(&mut g, false).note {
            if !n.tip.is_empty() && tips.last() != Some(&n.tip) {
                tips.push(n.tip.clone());
            }
            press(&mut g, Command::GotIt);
        }
    }
    assert_eq!(tips.iter().filter(|t| *t == "order:hire-and-sons").count(), 1, "{tips:?}");
}

#[test]
fn gear_is_bought_with_stock_options_and_works_at_once() {
    let mut g = company();
    let h = press(&mut g, Command::ToggleClients);
    let tape = button(&h, GEAR[0].name);
    assert!(!tape.enabled && tape.badge == "1 stock option");
    assert!(button(&h, GEAR[1].name).badge.starts_with("Opens at"));
    g.sim.state_mut().stock.earned = 3;
    let h = press(&mut g, Command::Close);
    assert!(h.list.is_none());
    let h = press(&mut g, Command::ToggleClients);
    let tape = button(&h, GEAR[0].name);
    assert!(tape.enabled && !owns(&g, Gear::LongTape));
    let h = press(&mut g, tape.command);
    assert!(owns(&g, Gear::LongTape) && !owns(&g, Gear::Scooter));
    assert!(button(&h, GEAR[0].name).badge == "Yours");
    // every piece the sim sells is one the client knows, in the same order
    assert_eq!(Gear::ALL.map(Gear::id).to_vec(), GEAR.iter().map(|g| g.id).collect::<Vec<_>>());
}

#[test]
fn a_sandbox_has_it_all_already() {
    let mut g = Game::new(Start::Sandbox(1));
    let h = press(&mut g, Command::ToggleClients);
    assert!(sections(&h).iter().all(|s| s.buttons.is_empty()) && sections(&h)[0].title.contains("sandbox"));
}
