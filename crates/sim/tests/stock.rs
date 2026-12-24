//! Stock options: deliveries earn them, and they buy the founder's gear.

use autonation_sim::config::{GEAR, STOCK};
use autonation_sim::scenarios::{GarageLineOptions, garage_line};
use autonation_sim::stages::belts::ship;
use autonation_sim::stock::{options, owns_gear, stock_options_view};
use autonation_sim::{ActionKind, CreateOptions, ItemKind, Sim};

fn company() -> Sim {
    Sim::create(3, CreateOptions { campaign: true, ..Default::default() })
}

fn deliver(sim: &mut Sim, kind: ItemKind, misread: bool, times: usize) {
    for _ in 0..times {
        ship(sim.world(), kind, misread);
    }
}

fn buy(sim: &mut Sim, id: &str) -> bool {
    let had = sim.state().stock.gear.len();
    sim.queue(ActionKind::BuyGear { id: id.into() });
    sim.step();
    sim.state().stock.gear.len() > had
}

#[test]
fn deliveries_fill_the_bar_and_each_option_takes_more_than_the_last() {
    let mut sim = company();
    deliver(&mut sim, ItemKind::Feature, false, STOCK.first as usize - 1);
    assert_eq!(options(sim.state()), 0);
    deliver(&mut sim, ItemKind::Feature, false, 1);
    assert_eq!(options(sim.state()), 1);
    let v = stock_options_view(sim.world()).unwrap();
    assert_eq!((v.bar, v.needed), (0.0, STOCK.first + STOCK.more));
}

#[test]
fn what_counts_is_what_a_delivery_is_worth() {
    let bar = |kind, misread| {
        let mut sim = company();
        deliver(&mut sim, kind, misread, 1);
        sim.state().stock.bar
    };
    let feature = bar(ItemKind::Feature, false);
    assert!(bar(ItemKind::Feature, true) < feature, "a misread one never fills it faster");
    assert_eq!(bar(ItemKind::AiFeature, false), 3.0 * feature);
}

#[test]
fn gear_is_bought_once_in_its_round_with_options_in_hand() {
    let mut sim = company();
    assert!(!buy(&mut sim, "long-tape"), "with nothing to pay it with");
    deliver(&mut sim, ItemKind::Feature, false, 200);
    let had = options(sim.state());
    assert!(!buy(&mut sim, "scooter"), "that one comes with the Seed round");
    assert_eq!(stock_options_view(sim.world()).unwrap().gear[1].opens_at, Some("Seed"));
    assert!(!buy(&mut sim, "jetpack"));
    assert!(buy(&mut sim, "long-tape"));
    assert!(!buy(&mut sim, "long-tape"), "one is enough");
    assert_eq!(options(sim.state()), had - GEAR[0].price);
    assert!(owns_gear(sim.state(), "long-tape") && !owns_gear(sim.state(), "laptop"));

    let again = Sim::deserialize(&sim.serialize()).unwrap();
    assert_eq!(again.state().stock, sim.state().stock);
}

#[test]
fn a_sandbox_has_all_the_gear_and_no_options() {
    let mut sim = garage_line(&GarageLineOptions::default());
    sim.run(4000);
    assert!(sim.state().stats.shipped > 0 && sim.state().stock.earned == 0);
    assert!(GEAR.iter().all(|g| owns_gear(sim.state(), g.id)));
    assert!(stock_options_view(sim.world()).is_none());
}
