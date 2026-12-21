//! The panel of one machine: how it is doing, how far its cycle is, what it needs, makes and
//! holds, and what can be done with it. Every number comes from the sim's views.

use autonation_sim::actions::next_model;
use autonation_sim::cash::money;
use autonation_sim::config::building;
use autonation_sim::inspect::{
    IoWhat, LiveState, NetLink, StatusState, StockLine, cash_view, cycle_progress, describe_machine, dismantle_view, js_num,
    ladder_view, machine_io, machine_status, rate, stock_view,
};

use crate::game::{Command, Game};
use crate::hud::{Button, pct};

/// How good or bad a machine's status is, for its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Good,
    /// short of something, or only just stopped
    Warn,
    /// stopped long enough to need the player
    Bad,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MachinePanel {
    pub id: u32,
    pub title: String,
    pub summary: String,
    pub tone: Tone,
    pub status: String,
    /// how far through its cycle, 0..1, and in words; None for machines that run no cycle
    pub progress: Option<(f32, String)>,
    pub needs: Vec<String>,
    pub makes: Vec<String>,
    /// what waits inside it
    pub holds: Vec<String>,
    /// who works here, its model, its speed
    pub facts: Vec<String>,
    pub buttons: Vec<Button>,
}

fn network(link: &NetLink) -> String {
    if link.connected { format!("network at {}", pct(link.ratio)) } else { "not connected".into() }
}

fn stock(l: &StockLine) -> String {
    format!("{} {} / {}", l.name, l.count, js_num(l.capacity))
}

/// The panel of machine `id`, or None if it is gone.
pub fn machine_panel(g: &mut Game, id: u32) -> Option<MachinePanel> {
    let m = g.sim.state().machine(id)?.clone();
    let def = building(m.ty);
    let w = g.sim.world();
    let v = describe_machine(w, id)?;
    let status = machine_status(w, id)?;
    let io = machine_io(w, id)?;
    let held = stock_view(w, id)?;

    let tone = match status.state {
        StatusState::Live(LiveState::Working) => Tone::Good,
        _ if status.alert => Tone::Bad,
        _ => Tone::Warn,
    };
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
            link.map_or(l.text.clone(), |n| format!("{}, {}", l.text, network(n)))
        })
        .collect();

    let mut facts = Vec::new();
    // sinks and suppliers have no speed of their own
    if def.output.is_some() {
        facts.push(format!("Speed {}", pct(v.speed)));
    }
    if let Some(model) = &m.model {
        facts.push(format!("Model {model}"));
    }
    if let Some(f) = v.failure_rate {
        facts.push(format!("Failure rate on the spec sheet {}", pct(f)));
    }
    if let Some(s) = v.supplies {
        facts.push(format!("Supplying {} {} now", rate(s.amount), s.unit.key()));
    }
    if let Some(h) = &v.human {
        facts.push(format!("{} ({}), {}", h.name, h.title, if h.staffed { "at work" } else { "nobody here" }));
    }
    if let Some(o) = &v.office {
        facts.push(format!("Developer: {}", o.developer));
    }

    let mut buttons = Vec::new();
    let mut add = |label: String, detail: String, command: Command, enabled: bool| {
        buttons.push(Button { label, detail, command, enabled })
    };
    let key = |k: &str| if g.touch { String::new() } else { k.to_string() };
    if v.jammed {
        add("Clear jam".into(), key("J"), Command::ClearJam, true);
    }
    let cash = cash_view(w).map(|c| c.cash);
    if let Some(ladder) = ladder_view(w, id) {
        if let Some(up) = ladder.automate {
            let price = if up.price > 0.0 { format!(" ({})", money(up.price)) } else { String::new() };
            let detail = match (up.unlocked, up.payback_seconds) {
                (false, _) => "Not open yet: see Research".into(),
                (true, Some(s)) if s > 0.0 => format!("Pays itself back in about {} s", s.round()),
                _ => key("T"),
            };
            let afford = cash.is_none_or(|c| c >= up.price);
            add(format!("Automate to {}{price}", up.title), detail, Command::Automate, up.unlocked && afford);
        }
        if let Some(down) = ladder.rehire {
            add(format!("Rehire: {}", down.title), key("Y"), Command::Rehire, true);
        }
    }
    if let Some(next) = m.model.as_deref().and_then(|now| next_model(w, now)) {
        add(format!("Upgrade to model {next}"), key("U"), Command::Upgrade, true);
    }
    add("Rotate".into(), key("R"), Command::Rotate, true);
    if let Some(d) = dismantle_view(w, id) {
        let back = d.refund.map(|r| format!(" ({} back)", money(r))).unwrap_or_default();
        let lost = match d.items_lost {
            0 => String::new(),
            1 => "The item inside is lost".into(),
            _ => "The items inside are lost".into(),
        };
        add(format!("Dismantle{back}"), lost, Command::DismantleOpen, true);
    }

    Some(MachinePanel {
        id,
        title: def.name.to_string(),
        summary: def.summary.to_string(),
        tone,
        status: status.message,
        progress,
        needs,
        makes: io.makes.iter().map(|l| l.text.clone()).collect(),
        holds: held.inputs.iter().map(stock).chain(held.outputs.iter().map(|l| format!("{}, ready", stock(l)))).collect(),
        facts,
        buttons,
    })
}
