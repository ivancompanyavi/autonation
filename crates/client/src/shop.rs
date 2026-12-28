//! The shops that hire us, seen from their back rooms: the brief of the job, what is worth knowing about it, and
//! the meter on the wall. What was asked, how far the line is and what a check found come from the sim
//! (`jobs.rs`); this words the rest and says which lights are on.

use autonation_sim::cash::money;
use autonation_sim::config::{JobDef, NARRATOR_VOICES, job, remark_voice};
use autonation_sim::inspect::js_num;
use autonation_sim::jobs::{JobStage, JobView, check_view, job_state, job_view, medal_words};
use autonation_sim::{EntityType, LineType, MachineType};
use glam::Vec3;

use crate::campus_guide::AreaLabel;
use crate::game::{Game, View};
use crate::guidance::{Mark, Objective, Objectives};
use crate::hud::{Note, Tone};
use crate::icons::Icon;
use crate::models::Placed;
use crate::motion::Pose;
use crate::row::{self, BACK_ROOMS, BackRoom};

/// The back room the player is in (or looks into from above), once its job is taken.
pub fn here(g: &Game) -> Option<&'static BackRoom> {
    let at = match g.view {
        View::Walk => g.player.feet + Vec3::Y,
        View::Overhead => g.overhead.focus + Vec3::Y,
    };
    let inside = |r: &&BackRoom| at.cmpge(r.lo).all() && at.cmple(r.hi).all();
    BACK_ROOMS.iter().filter(|_| row::OPEN).find(inside).filter(|r| job_state(g.sim.state(), r.job).is_some())
}

/// The back room that a place in the world is in, by its number in `BACK_ROOMS`.
pub fn room_at(p: Vec3) -> Option<usize> {
    let p = p + Vec3::Y * 0.5;
    BACK_ROOMS.iter().position(|r| p.cmpge(r.lo).all() && p.cmple(r.hi).all())
}

/// From farther than this (metres) nobody sees through the shop's window and the open door behind it.
const SEEN: f32 = 26.0;

/// Can what stands in a back room be seen from here? If not it need not be drawn, however many shops there are.
pub fn room_shows(g: &Game, room: usize) -> bool {
    let r = &BACK_ROOMS[room];
    let eye = g.camera().0;
    g.view == View::Overhead || eye.clamp(r.lo, r.hi).distance(eye) < SEEN && eye.y < r.hi.y
}

/// What can be built in a back room, in the order of the hotbar there: everything the job allows.
pub fn tools(r: &BackRoom) -> Vec<EntityType> {
    let lines = [EntityType::Belt, LineType::PowerLine.into(), LineType::ComputeLine.into()];
    lines.into_iter().chain(def(r).machines.iter().map(|&m| m.into())).collect()
}

/// What one of them costs the client, and whether there is that much left.
pub(crate) fn price(g: &Game, r: &BackRoom, ty: EntityType, tier: usize) -> (f64, bool) {
    let def = def(r);
    let price = autonation_sim::cash::price_at(ty, tier, def.room.x, def.room.y);
    (price, autonation_sim::jobs::spent(g.sim.state(), def) + price <= def.budget)
}

fn def(r: &BackRoom) -> &'static JobDef {
    job(r.job).expect("every back room has its job")
}

/// Is this something that only stands in shops?
pub fn small(ty: EntityType) -> bool {
    ty.machine().is_some_and(|m| autonation_sim::config::building(m).small)
}

// ------------------------------------------------------------------ the brief

/// The brief takes the place of the round's objectives while the player is in the room.
pub(crate) fn brief(g: &mut Game) -> Option<Objectives> {
    let r = here(g)?;
    let v = job_view(g.sim.world(), r.job)?;
    let def = def(r);
    let mut lines: Vec<Objective> = def.steps[..v.step.min(v.steps)].iter().map(|s| Objective { text: s.name.into(), mark: Mark::Done }).collect();
    let (now, how, progress) = match v.stage {
        JobStage::Underway => (format!("{}: {}", v.name, v.asks), v.why.to_string(), Some(progress(&v))),
        JobStage::Ready => (format!("Hand it over to {}", v.owner), format!("The line does all that was asked. {} is at the door of the shop and will sign.", v.owner), None),
        _ => ("The shop runs by itself".into(), v.next_medal.clone().map(|m| format!("It could still be better. {m}.")).unwrap_or_else(|| "Nobody could build it better.".into()), None),
    };
    lines.push(Objective { text: now, mark: Mark::Now });
    if g.touch {
        lines.retain(|l| l.mark == Mark::Now);
    }
    let mut facts = vec![("Out tray".to_string(), v.does.clone()), (format!("{}'s money", v.owner), format!("{} of {} spent", money(v.spent), money(v.budget)))];
    if v.stage != JobStage::Underway {
        facts.push(("Cells used".into(), v.cells.to_string()));
        facts.push((if v.stage == JobStage::Done { "Pays" } else { "Will pay" }.into(), format!("{} a minute", money(v.income))));
        if let Some(m) = v.medal {
            facts.push(("Medal".into(), medal_words(m).into()));
        }
    }
    Some(Objectives { round: v.shop.into(), done: v.step.min(v.steps), total: v.steps, lines, how, progress, keys: vec![], facts })
}

/// How far the line is: first it has to be fast and clean enough, then stay so for a while.
fn progress(v: &JobView) -> (String, f32) {
    if v.enough && v.clean {
        return (format!("Good: keep it up, {}%", (v.held * 100.0).floor()), v.held as f32);
    }
    let share = (v.rate / v.rate_asked).min(1.0) as f32;
    let speed = format!("{} of {} a minute", js_num(v.rate), js_num(v.rate_asked));
    (if v.enough { "Too many are fabricated".into() } else { speed }, share)
}

// ------------------------------------------------------------------ what is worth knowing

fn note(tip: String, title: &str, icon: Option<Icon>, text: String) -> Note {
    Note { title: title.into(), icon, text, tip, ..Note::default() }
}

/// A shop has a question for us, and nobody has been to see its owner yet.
pub(crate) fn asking(g: &mut Game) -> Option<Note> {
    BACK_ROOMS.iter().filter(|_| row::OPEN).find_map(|r| {
        let v = job_view(g.sim.world(), r.job)?;
        let tip = format!("shop:{}:asks", r.job);
        if v.stage != JobStage::Offered || g.sim.state().tutorial.tips_seen.contains(&tip) {
            return None;
        }
        let text = format!(
            "{} of {} has work that a machine could do. It is on Runway Row, across the avenue from the west gate: look for the exclamation mark. The job is there for whenever you like, and the shop pays for the machines.",
            v.owner, v.shop
        );
        let voice = NARRATOR_VOICES[remark_voice(g.sim.state().milestones_reached.len())].into();
        let says = format!("{} was at the gate and asked who is in charge. I said that was you.", v.owner);
        Some(Note { speaker: voice, says, ..note(tip, "Somebody in town is asking for you", None, text) })
    })
}

/// The shops that asked for us, on the map.
pub(crate) fn labels(g: &mut Game) -> Vec<AreaLabel> {
    let mut out = vec![];
    for r in BACK_ROOMS.iter().filter(|_| row::OPEN) {
        let Some(v) = job_view(g.sim.world(), r.job) else { continue };
        let (detail, tone) = match v.stage {
            JobStage::Closed => continue,
            JobStage::Offered => (format!("{} has a job for you", v.owner), Tone::Warn),
            JobStage::Underway => (format!("Step {} of {}: {}", v.step + 1, v.steps, v.asks), Tone::Warn),
            JobStage::Ready => (format!("{} is ready to sign", v.owner), Tone::Warn),
            JobStage::Done => (format!("Pays {} a minute", money(v.income)), Tone::Good),
        };
        out.push(AreaLabel { name: v.shop.into(), detail, tone, at: Vec3::new((r.lo.x + r.hi.x) / 2.0, 0.0, r.lo.z - 2.0) });
    }
    out
}

/// What the player needs to know in this room now and has not read yet, most urgent first.
pub(crate) fn lesson(g: &mut Game) -> Option<Note> {
    let r = here(g)?;
    let v = job_view(g.sim.world(), r.job)?;
    let tip = |what: &str| format!("shop:{}:{what}", r.job);
    let read = g.sim.state().tutorial.tips_seen.clone();
    let seen = |what: &str| read.contains(&tip(what));
    if v.stage != JobStage::Underway {
        return None;
    }
    let bots: Vec<(u32, String)> = g
        .sim
        .state()
        .entities
        .values()
        .filter_map(|e| e.as_machine())
        .filter(|m| m.ty == MachineType::ScreeningBot && autonation_sim::jobs::job_at(m.x, m.y).is_some_and(|j| j.id == r.job))
        .map(|m| (m.id, m.model.clone().unwrap_or_default()))
        .collect();
    let bot = Some(Icon::Type(MachineType::ScreeningBot.into()));
    if !seen("room") {
        let text = format!(
            "Machines here fit on a desk, and a cell is one metre. {}'s {} pay for them, never the company's cash. What you take away gives all its money back, so try things.",
            v.owner,
            money(v.budget)
        );
        return Some(note(tip("room"), "New: the back room", None, text));
    }
    if v.step >= 1 && !seen("fabricated") {
        let text = "One application in four was written by an AI for a person who does not exist. On paper it looks like any other: you can't tell, and neither can the matching desk. The meter on the wall can, but only afterwards: every red figure is a job given to nobody.";
        return Some(note(tip("fabricated"), "Fabricated applications", Some(Icon::Item(autonation_sim::ItemKind::Application)), text.into()));
    }
    // a hint: it goes by itself when the bot reads with another model
    if let Some((_, model)) = bots.iter().filter(|_| !seen("blind")).find(|(id, _)| check_view(g.sim.world(), *id).is_some_and(|c| c.blind)) {
        let text = format!("It runs model {model}, and model {model} writes the fabricated applications. Nobody finds fault with their own writing, so it stamps nothing. Open its panel and choose an older model.");
        return Some(note(tip("blind"), "This bot trusts everybody", bot, text));
    }
    let st = g.sim.state();
    let doubts = bots.iter().any(|(id, _)| st.machine(*id).is_some_and(|m| m.last_seen.is_some()));
    if doubts && !seen("doubted") {
        let text = "The bot stamps DOUBTED on every fabricated application, and on every honest person who is a little unusual: somebody with a gap year, or nineteen years in one job. Half of what it turns away is real. Its panel says why it doubted the last one.";
        return Some(note(tip("doubted"), "Doubted is not fabricated", bot, text.into()));
    }
    if v.step >= 2 && !seen("phone") {
        let text = "It rings their old boss. A real person comes out in front, stamped REAL. Nobody ever met a fabricated one: those leave at the red side. It takes 18 seconds a call, so send it only the people the bot doubted, and lead the real ones back to the line.";
        return Some(note(tip("phone"), "The phone is never wrong", Some(Icon::Type(MachineType::ReferencePhone.into())), text.into()));
    }
    None
}

// ------------------------------------------------------------------ the meter on the wall

pub const METER: &str = "models/job_meter.gltf";
/// Bars and figures on it, as in `crates/game3d/models/backroom.py`.
const BARS: usize = 10;
const FIGURES: usize = 20;
/// From one bar to the next, metres.
const BAR_GAP: f32 = 0.34;

/// The meter of every back room: which room it is of, and where it hangs.
pub fn meters() -> Vec<(&'static BackRoom, Placed)> {
    let hang = |r: &'static BackRoom| (r, Placed { file: METER, pos: r.meter, yaw: 0.0 });
    BACK_ROOMS.iter().filter(|_| row::OPEN).map(hang).collect()
}

/// What the meter shows, read once a frame.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Reading {
    bars: usize,
    asked: f32,
    good: bool,
    /// the last people placed, oldest first: true for a fabricated one
    people: Vec<bool>,
}

/// None while the job has not been taken: the meter is dark.
pub fn reading(g: &mut Game, r: &BackRoom) -> Option<Reading> {
    job_state(g.sim.state(), r.job)?;
    let v = job_view(g.sim.world(), r.job)?;
    let last = v.recent.len().saturating_sub(FIGURES);
    Some(Reading { bars: (v.rate + 1e-6) as usize, asked: v.rate_asked as f32, good: v.enough, people: v.recent[last..].to_vec() })
}

/// How a moving part of the meter is now.
pub fn meter_pose(node: &str, now: Option<&Reading>) -> Pose {
    let shown = |yes: bool| Pose { shown: yes, ..Pose::REST };
    let Some(r) = now else { return shown(false) };
    let Some((what, k)) = node.strip_prefix("move_").and_then(|n| n.rsplit_once('_')).and_then(|(what, k)| Some((what, k.parse::<usize>().ok()?))) else {
        // the mark of how many were asked for: the meter faces north, so its bars go west
        return Pose { shift: Vec3::NEG_X * BAR_GAP * r.asked.min(BARS as f32), ..Pose::REST };
    };
    match what {
        "bars" => shown(!r.good && k < r.bars),
        "enough" => shown(r.good && k < r.bars),
        "real" => shown(r.people.get(k) == Some(&false)),
        "nobody" => shown(r.people.get(k) == Some(&true)),
        _ => Pose::REST,
    }
}
