//! The panel of one machine: how it is doing, how far its cycle is, what it needs, makes and
//! holds, and what can be done with it. Every number comes from the sim's views.

use autonation_sim::actions::next_model;
use autonation_sim::cash::money;
use autonation_sim::entities::{entity_name, work};
use autonation_sim::jobs::{ReaderView, check_view, readers};
use autonation_sim::config::Unit;
use autonation_sim::world::World;
use autonation_sim::inspect::{
    IoWhat, NetLink, RecipeView, StockLine, cash_view, cycle_progress, describe_machine, dismantle_view, filter_view, js_num, known_quirk,
    PersonView, PostsView, ladder_view, link_view, machine_io, machine_status, posts_view, rate, recipes_view, stock_view,
};

use crate::game::{Command, Game};
use crate::guidance::{and, lower};
use crate::hud::{Button, Row, Section, Tone, Weight, pct, row, tone_of};
use crate::keys::Bind;
use crate::icons::{Icon, Sign};

/// Title of a smart splitter's list.
pub const FILTER: &str = "Out of its filter port goes";
/// Title of the list of what a building can be set to.
pub const RECIPES: &str = "What it does here";
/// Title of a screening bot's list.
pub const READS_WITH: &str = "It reads with";

/// Title of the list of who is waiting for a post.
pub const BENCH: &str = "Hired, without a post";
/// People without a post shown at once: the best ones.
const WAITING: usize = 4;

/// What waits inside a machine, kind by kind.
#[derive(Clone, Debug, PartialEq)]
pub struct Hold {
    pub icon: Icon,
    pub name: String,
    /// "3 / 10"
    pub count: String,
    /// how full it is, 0..1
    pub fill: f32,
    /// finished, waiting to leave
    pub ready: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MachinePanel {
    pub id: u32,
    pub icon: Icon,
    pub title: String,
    pub summary: String,
    pub tone: Tone,
    pub status: String,
    /// how far through its cycle, 0..1, and in words; None for machines that run no cycle
    pub progress: Option<(f32, String)>,
    pub needs: Vec<Row>,
    pub makes: Vec<Row>,
    pub holds: Vec<Hold>,
    /// its posts: who has them, who could be hired, who is waiting for one
    pub people: Vec<Section>,
    /// something to choose: its recipe, or what a smart splitter picks
    pub choice: Option<Section>,
    /// who works here, its model, its speed: (what, how much)
    pub facts: Vec<(String, String)>,
    pub buttons: Vec<Button>,
}

fn network(link: &NetLink) -> String {
    if link.connected { format!("network at {}", pct(link.ratio)) } else { "not connected".into() }
}

fn hold(l: &StockLine, ready: bool) -> Hold {
    Hold {
        icon: l.kind.map_or(Icon::Sign(Sign::People), Icon::Item),
        name: l.name.into(),
        count: format!("{} / {}", l.count, js_num(l.capacity)),
        fill: (l.count as f64 / l.capacity).clamp(0.0, 1.0) as f32,
        ready,
    }
}

/// A card for each recipe, with what goes into it, or how it opens. Two that take the same things say what they do.
fn recipes(all: Vec<RecipeView>) -> Section {
    let from: Vec<_> = all.iter().map(ingredients).collect();
    let card = |(i, r): (usize, RecipeView)| {
        let alike = from.iter().filter(|f| **f == from[i]).count() > 1;
        Button {
            detail: r.locked.clone().unwrap_or_else(|| if alike { r.summary.into() } else { format!("From {}", from[i]) }),
            icon: r.makes.map(Icon::Item),
            weight: if r.chosen { Weight::Primary } else { Weight::Normal },
            enabled: r.locked.is_none(),
            ..Button::new(r.name, Command::Recipe(r.id))
        }
    };
    Section { title: RECIPES.into(), columns: all.len().clamp(2, 4), buttons: all.into_iter().enumerate().map(card).collect() }
}

/// "0.5x".
fn times(speed: f64) -> String {
    format!("{}x", js_num(speed))
}

/// "Kim Nguyen (senior)", or that somebody is missing.
pub(crate) fn who(p: &PostsView) -> String {
    let all: Vec<_> = p.people.iter().map(|s| format!("{} ({})", s.name, s.title.to_lowercase())).collect();
    match (all.is_empty(), p.optional) {
        (false, _) => all.join("\n"),
        (true, true) => "nobody signs it off".into(),
        (true, false) => "nobody yet".into(),
    }
}

/// The posts of a building. Whoever is in one can be taken out of it; a free one can be filled from the agency
/// or with somebody who waits for a post.
fn posts(p: &PostsView) -> Vec<Section> {
    let free = p.count - p.people.len();
    let sign = Some(Icon::Sign(Sign::People));
    let person = |s: &PersonView, detail: &str, command: Command| Button {
        detail: detail.into(),
        icon: sign,
        badge: times(s.speed),
        badge_tone: Tone::Good,
        ..Button::new(format!("{}, {}", s.name, s.title.to_lowercase()), command)
    };
    let mut out = Vec::new();
    if !p.people.is_empty() {
        let buttons = p.people.iter().map(|s| person(s, "Works here. Take them off to give them another post", Command::Relieve(s.id)));
        out.push(Section { title: format!("People: {} of {}", p.people.len(), p.count), columns: 2, buttons: buttons.collect() });
    }
    if free > 0 {
        let hire = p.hire.iter().map(|h| Button {
            detail: h.locked.clone().unwrap_or_else(|| format!("Works at {} speed", times(h.speed))),
            icon: if h.locked.is_some() { Some(Icon::Sign(Sign::Locked)) } else { sign },
            badge: if h.price > 0.0 { money(h.price) } else { String::new() },
            badge_tone: if h.locked.is_some() { Tone::Plain } else if h.affordable { Tone::Good } else { Tone::Bad },
            // nobody in: this is what it waits for
            weight: if p.people.is_empty() && !p.optional && h.affordable { Weight::Primary } else { Weight::Normal },
            enabled: h.affordable,
            ..Button::new(h.title, Command::Hire(h.level))
        });
        let posts = if free == 1 { "a free post".to_string() } else { format!("{free} free posts") };
        let why = if p.optional { ", to sign off what the agent does" } else { "" };
        out.push(Section { title: format!("Hire somebody at Hire & Sons, for {posts}{why}. Paid once"), columns: 4, buttons: hire.collect() });
        let mut bench: Vec<_> = p.bench.iter().collect();
        bench.sort_by(|a, b| b.speed.total_cmp(&a.speed));
        if !bench.is_empty() {
            let more = bench.len().saturating_sub(WAITING);
            let title = if more > 0 { format!("{BENCH} (and {more} more)") } else { BENCH.into() };
            let buttons = bench.into_iter().take(WAITING).map(|s| person(s, "Costs nothing: put them to work here", Command::Assign(s.id)));
            out.push(Section { title, columns: 2, buttons: buttons.collect() });
        }
    }
    out
}

/// "code blocks and data".
fn ingredients(r: &RecipeView) -> String {
    let items = r.io.needs.iter().filter(|l| l.kind.is_some()).map(|l| lower(l.text.split(": ").next().unwrap_or_default()));
    and(&items.collect::<Vec<_>>())
}

/// What a link carries, and what is at its other end. Nothing for any other building.
pub(crate) fn link_facts(w: &mut World, id: u32) -> Vec<(String, String)> {
    let Some(l) = link_view(w, id) else { return Vec::new() };
    let unit = l.unit.key();
    let plugged = |yes: bool| if yes { "connected" } else { "nothing connected" };
    let mut out = vec![
        ("Tier".to_string(), l.name.to_string()),
        ("Carries at most".to_string(), format!("{} {unit}", js_num(l.capacity))),
        ("This end".to_string(), plugged(l.connected).to_string()),
        ("Other end".to_string(), format!("{}, {}", l.other_area, plugged(l.other_connected))),
    ];
    if l.unit != Unit::ItemsS {
        out.push(("Its network draws".into(), format!("{} {unit}{}", rate(l.load), if l.limits { ", held back by this link" } else { "" })));
    }
    out
}

/// The panel of machine `id`, or None if it is gone.
pub fn machine_panel(g: &mut Game, id: u32) -> Option<MachinePanel> {
    let m = g.sim.state().machine(id)?.clone();
    let def = work(&m);
    let w = g.sim.world();
    let v = describe_machine(w, id)?;
    let status = machine_status(w, id)?;
    let io = machine_io(w, id)?;
    let held = stock_view(w, id)?;

    let tone = tone_of(&status);
    let burning = v.burning.is_some();
    let progress = cycle_progress(w, id).map(|p| {
        let what = if burning { "of this piece burnt" } else { "of this cycle" };
        (p as f32, format!("{} {what}", pct(p)))
    });
    let needs = io
        .needs
        .iter()
        .map(|l| {
            let link = match l.what {
                IoWhat::Power => v.power.as_ref(),
                IoWhat::Compute => v.compute.as_ref(),
                _ => None,
            };
            let mut r = row(l);
            if let Some(n) = link {
                r.detail = format!("{}, {}", r.detail, network(n));
                r.tone = match (n.connected, n.ratio < 1.0) {
                    (false, _) => Tone::Bad,
                    (true, true) => Tone::Warn,
                    _ => Tone::Good,
                };
            }
            r
        })
        .collect();

    let mut facts = Vec::new();
    let mut fact = |what: &str, much: String| facts.push((what.to_string(), much));
    // sinks and suppliers have no speed of their own
    if def.output.is_some() {
        fact("Speed", pct(v.speed));
    }
    if let Some(model) = &m.model {
        fact("Model", model.clone());
        if let Some(q) = known_quirk(model) {
            fact("Its quirk", q.name.to_string());
            fact("What makes up for it", format!("{}: {}", entity_name(q.counter.into()), q.recipe));
        }
    }
    if let Some(f) = v.failure_rate {
        fact("Failure rate on the spec sheet", pct(f));
    }
    if let Some(m) = &v.manages {
        fact("Agents within its reach", m.agents.to_string());
        fact("Makes them faster by", pct(m.boost));
    }
    if let Some(boost) = v.managed {
        fact("Managed", format!("+{}", pct(boost)));
    }
    if let Some(s) = v.supplies {
        fact("Supplying now", format!("{} {}", rate(s.amount), s.unit.key()));
    }

    facts.extend(link_facts(w, id));
    let check = check_view(w, id);
    let readers = readers(w, id);
    if let Some(last) = check.as_ref().and_then(|c| c.last.clone()) {
        facts.push(("The last one it wondered about".into(), last));
    }

    let staff = posts_view(w, id);
    if let Some(p) = &staff {
        if let Some(c) = p.catch_chance {
            facts.push(("Mistakes they catch".into(), pct(c)));
        }
    }
    if let Some(o) = &v.office {
        facts.push(("Bugs".into(), format!("{} / {}", o.bugs, js_num(o.bug_storage))));
    }

    let choice = filter_view(w, id).map(|options| Section {
        title: FILTER.into(),
        columns: 5,
        buttons: options
            .into_iter()
            .map(|o| Button {
                icon: Some(Icon::Item(o.kind)),
                weight: if o.chosen { Weight::Primary } else { Weight::Normal },
                // the chosen one again: no filter
                ..Button::new(o.name, Command::Filter((!o.chosen).then_some(o.kind)))
            })
            .collect(),
    });
    let choice = choice.or_else(|| recipes_view(w, id).map(recipes));
    let choice = choice.or_else(|| {
        let card = |r: &ReaderView| Button {
            detail: if r.blind { "Trusts them all: it writes the fabricated ones" } else { "Doubts every fabricated one" }.into(),
            icon: Some(Icon::Sign(Sign::Model)),
            weight: if r.chosen { Weight::Primary } else { Weight::Normal },
            ..Button::new(format!("Model {}", r.model), Command::Model(r.model))
        };
        // the last few: there is no end to models
        let some = &readers[readers.len().saturating_sub(4)..];
        (!some.is_empty()).then(|| Section { title: READS_WITH.into(), columns: 4, buttons: some.iter().map(card).collect() })
    });

    let mut buttons = Vec::new();
    let (own, touch) = (g.settings.keys.clone(), g.touch);
    let key = |b: Bind| if touch { String::new() } else { own.cap(b) };
    if v.jammed {
        let detail = "Throws away what is stuck at its input, so it can go on".into();
        buttons.push(Button { detail, key: key(Bind::ClearJam), weight: Weight::Primary, ..Button::new("Clear jam", Command::ClearJam) });
    }
    let cash = cash_view(w).map(|c| c.cash);
    if let Some(ladder) = ladder_view(w, id) {
        if let Some(up) = ladder.automate {
            let detail = match (up.unlocked, up.payback_seconds) {
                (false, _) => "Not open yet: see Research".into(),
                (true, Some(s)) if s > 0.0 => format!("Pays itself back in about {} s", s.round()),
                _ => String::new(),
            };
            let afford = cash.is_none_or(|c| c >= up.price);
            buttons.push(Button {
                detail,
                key: key(Bind::Automate),
                badge: if up.price > 0.0 { money(up.price) } else { String::new() },
                badge_tone: if afford { Tone::Good } else { Tone::Bad },
                weight: Weight::Primary,
                enabled: up.unlocked && afford,
                ..Button::new(format!("Automate to {}", up.name), Command::Automate)
            });
        }
    }
    if let Some(next) = m.model.as_deref().filter(|_| readers.is_empty()).and_then(|now| next_model(w, now)) {
        buttons.push(Button { key: key(Bind::Upgrade), ..Button::new(format!("Upgrade to model {next}"), Command::Upgrade) });
    }
    if let Some(next) = link_view(w, id).and_then(|l| l.next) {
        let afford = cash.is_none_or(|c| c >= next.price);
        buttons.push(Button {
            detail: if next.open { "Both ends at once".into() } else { "Not open yet: see Research".into() },
            key: key(Bind::Upgrade),
            badge: if cash.is_some() { money(next.price) } else { String::new() },
            badge_tone: if afford { Tone::Good } else { Tone::Bad },
            weight: Weight::Primary,
            enabled: next.open && afford,
            ..Button::new(format!("Upgrade to {}", next.name), Command::Upgrade)
        });
    }
    buttons.push(Button { key: key(Bind::Rotate), ..Button::new("Rotate", Command::Rotate) });
    if let Some(d) = dismantle_view(w, id) {
        buttons.push(Button {
            detail: match d.items_lost {
                0 => String::new(),
                1 => "The item inside is lost".into(),
                _ => "The items inside are lost".into(),
            },
            badge: d.refund.map(|r| format!("{} back", money(r))).unwrap_or_default(),
            weight: Weight::Danger,
            ..Button::new("Dismantle", Command::DismantleOpen)
        });
    }

    Some(MachinePanel {
        id,
        icon: Icon::Type(m.ty.into()),
        title: def.name.to_string(),
        // what a check does depends on how it is set up
        summary: check.map_or(def.summary.to_string(), |c| c.how),
        tone,
        status: status.message,
        progress,
        needs,
        makes: io.makes.iter().map(row).collect(),
        holds: held.inputs.iter().map(|l| hold(l, false)).chain(held.outputs.iter().map(|l| hold(l, true))).collect(),
        people: staff.as_ref().map(posts).unwrap_or_default(),
        choice,
        facts,
        buttons,
    })
}
