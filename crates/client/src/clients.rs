//! The Clients window: orders of the clients with a name, the recipes they teach, and what the founder buys with
//! stock options. It also has the cards that say something is waiting there. What an order asks for and what
//! anything costs is the sim's business (`autonation_sim::clients`, `autonation_sim::stock`).

use autonation_sim::cash::money;
use autonation_sim::clients::{ClientView, LessonView, OrderStage, clients_view};
use autonation_sim::config::building;
use autonation_sim::inspect::js_num;
use autonation_sim::stock::{GearView, stock_options_view};

use crate::errands::{on, speaks_for};
use crate::game::{Command, Game};
use crate::hud::{Button, Note, Section, Tone, Weight};
use crate::icons::{Icon, Sign};

pub const TITLE: &str = "Clients";

fn lesson(c: &ClientView, l: &LessonView) -> Button {
    Button {
        detail: format!("{}: {}", building(l.building).name, l.summary),
        icon: Some(Icon::Type(l.building.into())),
        weight: Weight::Primary,
        ..Button::new(l.name, Command::Learn(c.id, l.id))
    }
}

/// An order, and what the client can teach for it.
fn order(c: &ClientView, in_person: bool) -> Button {
    let names: Vec<String> = c.lessons.iter().map(|l| format!("{} ({})", l.name, building(l.building).name)).collect();
    let (icon, badge) = match c.stage {
        OrderStage::Offered => (Sign::Speech, if in_person { "In town" } else { "Take it" }.to_string()),
        OrderStage::Underway => (Sign::Shipped, format!("{} of {}", js_num(c.count as f64), js_num(c.target as f64))),
        _ => (Sign::Done, format!("{}/min", money(c.pays))),
    };
    let detail = match c.stage {
        OrderStage::Offered if in_person => {
            let who = speaks_for(c.id);
            format!("{}, {}, is on Runway Row and wants to talk to you.\n{}. Pays {} a minute from then on", who.name, who.role, c.asks, money(c.pays))
        }
        OrderStage::Offered | OrderStage::Underway => format!("{}.\nPays {} a minute from then on. Teaches one of: {}", c.asks, money(c.pays), names.join(", ")),
        OrderStage::Served => format!("Taught us: {}", c.learned.unwrap_or_default()),
        _ => "Served. Choose what they teach us, above".into(),
    };
    Button {
        detail,
        icon: Some(Icon::Sign(icon)),
        badge,
        badge_tone: if c.stage == OrderStage::Offered { Tone::Plain } else { Tone::Good },
        progress: (c.stage == OrderStage::Underway).then(|| c.count as f32 / c.target as f32),
        enabled: c.stage == OrderStage::Offered && !in_person,
        ..Button::new(c.name, Command::TakeOrder(c.id))
    }
}

fn gear(v: &GearView) -> Button {
    let price = format!("{} stock option{}", v.price, if v.price == 1 { "" } else { "s" });
    let (icon, badge, badge_tone) = match v.opens_at {
        _ if v.owned => (Some(Icon::Sign(Sign::Done)), "Yours".into(), Tone::Plain),
        Some(round) => (Some(Icon::Sign(Sign::Locked)), format!("Opens at {round}"), Tone::Plain),
        None => (None, price, if v.affordable { Tone::Good } else { Tone::Bad }),
    };
    Button {
        detail: v.summary.into(),
        icon,
        badge,
        badge_tone,
        enabled: !v.owned && v.opens_at.is_none() && v.affordable,
        ..Button::new(v.name, Command::BuyGear(v.id))
    }
}

pub(crate) fn window(g: &mut Game) -> Vec<Section> {
    let in_person = on(g);
    let w = g.sim.world();
    let clients = clients_view(w);
    let Some(stock) = stock_options_view(w) else {
        return vec![Section { title: "Clients come to companies. In a sandbox you know every recipe and own all the gear".into(), columns: 1, buttons: vec![] }];
    };
    let mut out = Vec::new();
    for c in clients.iter().filter(|c| c.stage == OrderStage::Teaching) {
        out.push(Section { title: format!("{} can teach you one of these for good", c.name), columns: c.lessons.len(), buttons: c.lessons.iter().map(|l| lesson(c, l)).collect() });
    }
    let of = |stages: &[OrderStage]| clients.iter().filter(|c| stages.contains(&c.stage)).map(|c| order(c, in_person)).collect::<Vec<_>>();
    let open = of(&[OrderStage::Offered, OrderStage::Underway]);
    if !open.is_empty() {
        out.push(Section { title: "Orders. There is no hurry: what spoils one only starts its count again".into(), columns: 2, buttons: open });
    }
    if let Some(next) = clients.iter().find_map(|c| c.opens_at) {
        out.push(Section { title: format!("The next clients hear of you at {next}"), columns: 1, buttons: vec![] });
    }
    let filled = format!("the next one after {} more features' worth of deliveries", js_num((stock.needed - stock.bar).ceil()));
    let title = format!("Founder's gear: {} stock option{}, {filled}", stock.options, if stock.options == 1 { "" } else { "s" });
    out.push(Section { title, columns: 3, buttons: stock.gear.iter().map(gear).collect() });
    let served = of(&[OrderStage::Served, OrderStage::Teaching]);
    if !served.is_empty() {
        out.push(Section { title: "Served, and paying every minute".into(), columns: 3, buttons: served });
    }
    out
}

/// The card for something that waits in the window and that the player has not been told of: what a client teaches,
/// an order, then gear they can buy. `seen` says which cards were put away.
pub(crate) fn news(g: &mut Game, seen: impl Fn(&str) -> bool) -> Option<Note> {
    let in_person = on(g);
    let w = g.sim.world();
    let clients = clients_view(w);
    let at = |stage: OrderStage, key: &str| clients.iter().find(|c| c.stage == stage && !seen(&format!("{key}:{}", c.id))).map(|c| (c, format!("{key}:{}", c.id)));
    if let Some((c, tip)) = at(OrderStage::Teaching, "taught") {
        let text = format!("They pay {} a minute from now on, and will teach you a recipe. Choose it in Clients.", money(c.pays));
        return Some(Note { title: format!("{} is served", c.name), icon: Some(Icon::Sign(Sign::Done)), text, tip, ..Note::default() });
    }
    if let Some((c, tip)) = at(OrderStage::Offered, "order") {
        let text = if in_person {
            let who = speaks_for(c.id);
            format!("{}, {}, is on Runway Row and would like a word: look for the exclamation mark. There is no hurry, and an order pays for good.", who.name, who.role)
        } else {
            format!("{}. Take the order in Clients. There is no hurry, and it pays for good.", c.asks)
        };
        return Some(Note { title: format!("New client: {}", c.name), icon: Some(Icon::Sign(Sign::Speech)), text, tip, ..Note::default() });
    }
    let stock = stock_options_view(w)?;
    let item = stock.gear.iter().find(|v| !v.owned && v.affordable && v.opens_at.is_none() && !seen(&format!("gear:{}", v.id)))?;
    Some(Note {
        title: format!("You can afford the {}", item.name.to_lowercase()),
        icon: Some(Icon::Sign(Sign::Valuation)),
        text: format!("{} It costs {} of your {} stock options, in Clients. Deliveries earn you more.", item.summary, item.price, stock.options),
        tip: format!("gear:{}", item.id),
        ..Note::default()
    })
}
