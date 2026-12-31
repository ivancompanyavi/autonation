//! Errands in town (Ivan, 2026-12-31: the player needs a reason to go there, visit people and explore, from the
//! first rounds on). The rule: the first time in person, after that from the campus. Three things that a window
//! could do begin with somebody on Runway Row:
//! - hiring: the first post is filled at Hire & Sons, and every new level is met there once;
//! - orders: each client with a name asks for theirs in a conversation;
//! - pitches: every round is closed at the Accelerator.
//!
//! The rules stay the sim's: a conversation queues the same action that the window queues (`talk::Deed`). Where there
//! is no street, as on the web, and in games that are ready made, the windows do it all as before (`on`).

use std::collections::VecDeque;

use autonation_sim::cash::charges;
use autonation_sim::config::{Level, ObjectiveGoal, Opens, building};
use autonation_sim::sprints::is_open;
use autonation_sim::staff::{everybody, refusal};
use autonation_sim::{ActionKind, GameState};
use glam::{Vec2, Vec3};

use crate::campus_guide::AreaLabel;
use crate::cast::{CAST, Character};
use crate::crowd::yaw_to;
use crate::faces::{self, Face};
use crate::game::Game;
use crate::hud::Tone;
use crate::people::{self, Carry, Figure, STRIDE, standing, walking};
use crate::room;
use crate::row;
use crate::scene::footprint_centre;
use crate::talk::{self, Deed, If};

/// Does this company have to go to town for these things?
pub fn on(g: &Game) -> bool {
    let st = g.sim.state();
    g.in_town && !g.company.ready_made && st.campaign && st.campus
}

// ------------------------------------------------------------------ hiring

/// Kept with the tips that were seen: Mr Hire has introduced people of this level.
fn card(level: Level) -> String {
    format!("card:{}", level.key())
}

/// Can people of this level be hired from the campus? Whoever has had one before needs no introduction.
pub fn knows(g: &Game, level: Level) -> bool {
    let st = g.sim.state();
    !on(g) || (level == Level::Junior && st.hired > 0) || everybody(st).any(|(s, _)| s.level == level) || st.tutorial.tips_seen.contains(&card(level))
}

/// The building that the first person we hire is for: one with nobody in it.
fn empty_post(st: &GameState) -> Option<(u32, i32, i32)> {
    let empty = |m: &&autonation_sim::types::MachineEntity| building(m.ty).posts.is_some() && m.staff.is_empty() && refusal(st, m, Level::Junior).is_none();
    st.entities.values().filter_map(|e| e.as_machine()).find(empty).map(|m| (m.id, m.x, m.y))
}

/// Mr Hire has somebody for our first post, and we can pay for them.
pub(crate) fn recruits(g: &Game) -> bool {
    let st = g.sim.state();
    !knows(g, Level::Junior) && empty_post(st).is_some() && (!charges(st) || st.company.cash >= Level::Junior.def().price)
}

/// Mr Hire has people of a level that we have not met.
pub(crate) fn introduces(g: &Game, level: Level) -> bool {
    level != Level::Junior && knows(g, Level::Junior) && is_open(g.sim.state(), Opens::Level(level)) && !knows(g, level)
}

pub(crate) const MEET_FIRST: &str = "Meet them first: Mr Hire, at Hire & Sons, has somebody";
pub(crate) const PITCH_THERE: &str = "The investors listen at the Accelerator, on Runway Row";

// ------------------------------------------------------------------ what a conversation sets going

/// What was agreed happens.
pub(crate) fn perform(g: &mut Game, deed: Deed) {
    match deed {
        Deed::TakeJob(job) => g.queue(ActionKind::TakeJob { job: job.into() }),
        Deed::HandOver(job) => g.queue(ActionKind::HandOver { job: job.into() }),
        Deed::Hire => {
            if let Some((id, x, y)) = empty_post(g.sim.state()) {
                g.queue(ActionKind::Hire { x, y, level: Level::Junior });
                g.newcomer = Some(Newcomer::new(id, g.player.feet));
            }
        }
        Deed::Meet(level) => g.queue(ActionKind::DismissTip { tip: card(level) }),
        Deed::TakeOrder(client) => g.queue(ActionKind::TakeOrder { client: client.into() }),
        Deed::Pitch => g.queue(ActionKind::Pitch),
    }
}

// ------------------------------------------------------------------ who to see

/// Who has this client's order to give.
pub fn speaks_for(client: &str) -> &'static Character {
    let theirs = |c: &&Character| c.talks.iter().flat_map(|t| t.when).any(|w| matches!(w, If::Order(id) if *id == client));
    CAST.iter().find(theirs).unwrap_or_else(|| panic!("nobody speaks for {client}"))
}

/// Who takes us to the investors, with so many rounds closed.
pub fn host(closed: u8) -> &'static Character {
    let theirs = |c: &&Character| c.talks.iter().any(|t| t.when.contains(&If::Pitch) && t.when.iter().any(|w| matches!(w, If::Rounds(a, b) if (*a..=*b).contains(&closed))));
    CAST.iter().find(theirs).unwrap_or_else(|| panic!("nobody hears the pitch after round {closed}"))
}

/// What the goal says about who has what is wanted. Not how to get there: that is for whoever asks.
pub(crate) fn who_has(g: &Game, goal: ObjectiveGoal) -> Option<&'static str> {
    match goal {
        ObjectiveGoal::Hire { .. } if !knows(g, Level::Junior) => Some("A room only works with somebody in it. Mr Hire has people: he is at the door of Hire & Sons, on Runway Row."),
        ObjectiveGoal::Pitch if on(g) => Some("The investors are at the Accelerator, at the far end of Runway Row."),
        _ => None,
    }
}

/// The way there, as Aurora explains it.
pub fn way(g: &Game, goal: ObjectiveGoal) -> Option<String> {
    match goal {
        ObjectiveGoal::Hire { .. } if !knows(g, Level::Junior) => {
            Some("Leave by the west gate and cross the avenue. The first shop on the left is Hire & Sons, and Mr Hire stands at the door. You pay him once, and nobody ever asks about a salary.".into())
        }
        ObjectiveGoal::Pitch if on(g) => {
            let host = host(room::rounds_closed(g.sim.state()));
            Some(format!("Leave by the west gate and go down Runway Row, all the way to the Accelerator. {} takes you to the investors.", host.name))
        }
        _ => None,
    }
}

/// On the map: everybody who has something to agree on. Shops with a job have a name of their own there.
pub(crate) fn labels(g: &mut Game) -> Vec<AreaLabel> {
    if !on(g) {
        return Vec::new();
    }
    let (now, deeds) = (g.now(), g.deeds());
    let mut out = Vec::new();
    for who in talk::givers() {
        let (Some(c), Some((at, _))) = (talk::character(who), g.crowd.place(who, now, deeds)) else { continue };
        let detail = match talk::topic(g, c).and_then(|t| talk::deed_of(t.replies)) {
            Some(Deed::Hire | Deed::Meet(_)) => "Has somebody for you",
            Some(Deed::TakeOrder(_)) => "Has an order for you",
            Some(Deed::Pitch) => "The investors are in",
            Some(Deed::TakeJob(_) | Deed::HandOver(_)) | None => continue,
        };
        out.push(AreaLabel { name: c.name.into(), detail: detail.into(), tone: Tone::Warn, at });
    }
    out
}

// ------------------------------------------------------------------ the first one we hire walks to work

/// Where they wait, beside Mr Hire.
pub const WAITS: (Vec3, f32) = (Vec3::new(-43.1, 0.0, 98.7), 0.0);
/// How far behind the player they walk, and how fast at most (metres, and metres a second).
const BEHIND: f32 = 1.7;
const BRISK: f32 = 6.5;
const STEPS: f32 = 2.2;
/// This near their building they are at work, and this far from the player they find it by themselves.
const THERE: f32 = 6.0;
const LOST: f32 = 30.0;
/// Seconds after which they stop following whoever goes for a stroll.
const PATIENCE: f32 = 150.0;

/// Somebody on their way to their first day. They have the post already: this is only where they are seen.
#[derive(Clone, Debug, PartialEq)]
pub struct Newcomer {
    machine: u32,
    /// where the player went, oldest first
    trail: VecDeque<Vec3>,
    pos: Vec3,
    yaw: f32,
    /// cycles of walking, 0..1 from standing to walking, and seconds since they set off
    cycle: f32,
    pace: f32,
    since: f32,
}

fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}

impl Newcomer {
    fn new(machine: u32, player: Vec3) -> Newcomer {
        Newcomer { machine, trail: VecDeque::from([player]), pos: WAITS.0, yaw: WAITS.1, cycle: 0.0, pace: 0.0, since: 0.0 }
    }

    fn follow(&mut self, dt: f32, player: Vec3) {
        self.since += dt;
        if self.trail.back().is_none_or(|p| p.distance(player) > 0.4) {
            self.trail.push_back(player);
        }
        // along the player's own way, which has no walls in it
        let left = |s: &Newcomer| s.trail.iter().fold((0.0, s.pos), |(sum, from), &to| (sum + from.distance(to), to)).0;
        let gap = left(self) - BEHIND;
        let speed = (gap * 1.6).clamp(0.0, BRISK);
        let speed = if speed < 0.3 { 0.0 } else { speed };
        let mut step = speed * dt;
        // with a box in both arms nobody takes more steps a second than this
        self.cycle += (speed / STRIDE).min(STEPS) * dt;
        while step > 0.0 && let Some(&next) = self.trail.front() {
            let to = next - self.pos;
            if flat(to).length() > 0.01 {
                let toward = yaw_to(self.pos, next);
                let off = (toward - self.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                self.yaw += off * (10.0 * dt).min(1.0);
            }
            if to.length() > step {
                self.pos += to.normalize() * step;
                break;
            }
            step -= to.length();
            self.pos = next;
            self.trail.pop_front();
        }
        let up = if speed > 0.0 { dt } else { -dt };
        self.pace = (self.pace + up / 0.3).clamp(0.0, 1.0);
    }
}

/// Is the one hired for this building still on the way to it?
pub fn on_the_way(g: &Game, machine: u32) -> bool {
    g.newcomer.as_ref().is_some_and(|n| n.machine == machine)
}

/// Every frame: they walk along until they are there.
pub(crate) fn follow(g: &mut Game, dt: f32) {
    let Some(mut n) = g.newcomer.take() else { return };
    let feet = g.player.feet;
    if !g.covered() {
        n.follow(dt.min(0.1), feet);
    }
    let at = g.sim.state().machine(n.machine).map(|m| footprint_centre(m.x, m.y, building(m.ty).size));
    let there = at.is_none_or(|at| at.distance(n.pos) < THERE);
    if !there && n.since < PATIENCE && n.pos.distance(feet) < LOST {
        g.newcomer = Some(n);
    }
}

/// Where they are and how they hold themselves: beside Mr Hire while he has them for us, then behind the player.
pub fn newcomer(g: &Game) -> Option<row::Passer> {
    let now = g.now();
    if let Some(n) = &g.newcomer {
        let still = standing(now, Carry::Box);
        let figure: Figure = still.blend(&walking(n.cycle, now, Carry::Box), n.pace);
        return Some(row::Passer { pos: n.pos, yaw: n.yaw, figure: Some(figure) });
    }
    (row::in_sight(g.camera().0) && recruits(g)).then(|| row::Passer { pos: WAITS.0, yaw: WAITS.1, figure: Some(standing(now, Carry::Box)) })
}

/// Their model.
pub fn newcomer_file() -> &'static str {
    people::looks(Level::Junior)
}

pub fn newcomer_face(g: &Game) -> Face {
    faces::face(g.now(), 7.0, None)
}
