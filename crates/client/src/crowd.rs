//! The people one can walk up to, and the machines of the street: where each of them is now. They follow their
//! own way (`people::founders`, `row`) until something holds them up: the player in front of them, whoever
//! stopped ahead of them, or a conversation, for which they also turn round. Then they go on from there.

use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3};

use crate::people::{self, Carry, FOUNDERS, Founder, smooth, standing};
use crate::room::Deeds;
use crate::row::{self, FLEET, Passer};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Who {
    /// one of the two in the Garage
    Founder(usize),
    /// somebody on Runway Row, as `row::person` counts them
    Passer(usize),
    /// something on Runway Row, as `row::machine` counts them
    Machine(usize),
}

/// What sets somebody apart from their usual way.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct Manner {
    /// seconds they have been held up so far
    lost: f32,
    /// 0 on their way, 1 at a stop
    pause: f32,
    /// how far they have turned round to the player, 0..1, and which way that is
    turned: f32,
    toward: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Crowd {
    manners: BTreeMap<Who, Manner>,
    now: f32,
}

/// Seconds it takes to stop or set off, and to turn round.
const STOPPING: f32 = 0.35;
const TURNING: f32 = 0.45;
/// How near in front of them somebody stops for the player, and behind another of their kind (metres).
const PERSON_ROOM: f32 = 1.3;
const MACHINE_ROOM: f32 = 2.2;
/// How close the player gets: to a person, and to a machine.
const ELBOW_ROOM: f32 = 0.6;
const BUMPER_ROOM: f32 = 0.85;

fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}

/// Which way to look from one place to another.
pub fn yaw_to(from: Vec3, to: Vec3) -> f32 {
    (from.x - to.x).atan2(from.z - to.z)
}

fn turn(from: f32, to: f32, share: f32) -> f32 {
    from + ((to - from + PI).rem_euclid(TAU) - PI) * smooth(share)
}

/// `x` on its way to 1 or 0.
fn ease(x: f32, up: bool, step: f32) -> f32 {
    if up { (x + step).min(1.0) } else { (x - step).max(0.0) }
}

impl Crowd {
    fn manner(&self, who: Who) -> Manner {
        self.manners.get(&who).copied().unwrap_or_default()
    }

    /// Everybody who is somewhere, as far as the company is.
    fn all() -> impl Iterator<Item = Who> {
        let founders = (0..FOUNDERS.len()).map(Who::Founder);
        let machines = if row::OPEN { FLEET.len() } else { 0 };
        founders.chain((0..row::people_count()).map(Who::Passer)).chain((0..machines).map(Who::Machine))
    }

    /// Where somebody is and which way they look.
    pub fn place(&self, who: Who, now: f32, deeds: Deeds) -> Option<(Vec3, f32)> {
        let m = self.manner(who);
        let t = now - m.lost;
        let (pos, yaw) = match who {
            Who::Founder(i) => people::founders(t).get(i).map(|f| (f.pos, f.yaw)),
            Who::Passer(i) => row::place(i, t, deeds),
            Who::Machine(i) => row::machine(i, t, deeds).map(|p| (p.pos, p.yaw)),
        }?;
        Some((pos, turn(yaw, m.toward, m.turned)))
    }

    /// Everybody near a place, and where they are.
    pub fn near(&self, at: Vec3, within: f32, now: f32, deeds: Deeds) -> Vec<(Who, Vec3)> {
        let street = row::in_sight(at);
        let there = |who: &Who| street || matches!(who, Who::Founder(_));
        let close = |p: Vec3| flat(p).distance(flat(at)) < within && (p.y - at.y).abs() < 1.5;
        Crowd::all().filter(there).filter_map(|who| Some((who, self.place(who, now, deeds)?.0))).filter(|&(_, p)| close(p)).collect()
    }

    pub fn founder(&self, i: usize, now: f32) -> Founder {
        let m = self.manner(Who::Founder(i));
        let mut f = people::founders(now - m.lost)[i];
        if m.pause > 0.0 {
            let holds = f.figure.carrying;
            // the one who does the rounds has a mug, the other a pen that is nowhere in the way
            f.figure = f.figure.blend(&standing(now, if i == 1 { Carry::Mug } else { Carry::Nothing }), smooth(m.pause));
            f.figure.carrying = holds;
        }
        f.yaw = turn(f.yaw, m.toward, m.turned);
        f.figure = f.figure.attentive(smooth(m.turned));
        f
    }

    pub fn passer(&self, i: usize, now: f32, deeds: Deeds) -> Option<Passer> {
        let m = self.manner(Who::Passer(i));
        let (pos, yaw) = self.place(Who::Passer(i), now, deeds)?;
        Some(Passer { pos, yaw, figure: Some(row::figure(i, now - m.lost, now, 1.0 - smooth(m.pause)).attentive(smooth(m.turned))) })
    }

    pub fn machine(&self, i: usize, now: f32, deeds: Deeds) -> Option<Passer> {
        row::machine(i, now - self.manner(Who::Machine(i)).lost, deeds)
    }

    /// One frame: `dt` seconds have passed for the player, and it is `now` in the game (whose time may stand still
    /// or run faster). The player's feet are at `feet`, and they are talking to `talking`.
    pub fn step(&mut self, dt: f32, now: f32, deeds: Deeds, feet: Vec3, talking: Option<Who>) {
        let ran = now - self.now;
        self.now = now;
        if ran.abs() > 5.0 {
            // another game, or a jump in time
            self.manners.clear();
            return;
        }
        // a pause takes back the part of a tick that was already under way
        let ran = ran.max(0.0);
        if !row::in_sight(feet) {
            // nobody sees them catch up
            self.manners.retain(|who, _| matches!(who, Who::Founder(_)));
        }
        let near = self.near(feet, MACHINE_ROOM.max(PERSON_ROOM) + 1.0, now, deeds);
        let held: Vec<Who> = Crowd::all()
            .filter(|&who| talking == Some(who) || near.iter().any(|n| n.0 == who) && self.faces(who, feet, now, deeds) || self.queues(who, now, deeds))
            .collect();
        for who in held.iter().chain(&talking) {
            self.manners.entry(*who).or_default();
        }
        for (who, m) in &mut self.manners {
            let was = m.pause;
            m.pause = ease(m.pause, held.contains(who), dt.max(ran) / STOPPING);
            m.lost += ran * (was + m.pause) / 2.0;
            m.turned = ease(m.turned, talking == Some(*who), dt / TURNING);
        }
        if let Some(who) = talking
            && let Some((pos, _)) = self.place(who, now, deeds)
            && let Some(m) = self.manners.get_mut(&who)
        {
            m.toward = yaw_to(pos, feet);
        }
        self.manners.retain(|_, m| *m != Manner { toward: m.toward, ..Manner::default() });
    }

    /// Is the player right in front of somebody on the move?
    fn faces(&self, who: Who, feet: Vec3, now: f32, deeds: Deeds) -> bool {
        let room = if matches!(who, Who::Machine(_)) { MACHINE_ROOM } else { PERSON_ROOM };
        let Some((pos, yaw)) = self.place(who, now, deeds) else { return false };
        let to = flat(feet) - flat(pos);
        let ahead = Vec2::new(-yaw.sin(), -yaw.cos());
        let moves = match who {
            Who::Founder(i) => i == 1,
            Who::Passer(i) => row::strolls(i),
            Who::Machine(_) => true,
        };
        moves && to.length() < room && to.dot(ahead) > 0.6 * to.length()
    }

    /// Has the one ahead stopped, so that this one has to wait behind them?
    fn queues(&self, who: Who, now: f32, deeds: Deeds) -> bool {
        let on_the_way = |w: Who| self.manner(w).lost;
        let there = |w: Who| self.place(w, now, deeds).is_some();
        match who {
            Who::Founder(_) => false,
            Who::Passer(i) if !row::strolls(i) => false,
            Who::Passer(i) => (0..row::people_count()).take_while(|&j| row::strolls(j)).any(|j| {
                let gap = || row::strollers_apart((i, now - on_the_way(who)), (j, now - on_the_way(Who::Passer(j))));
                j != i && gap() < PERSON_ROOM && there(Who::Passer(j))
            }),
            Who::Machine(i) => (0..FLEET.len()).any(|j| {
                let gap = || row::machines_apart((i, now - on_the_way(who)), (j, now - on_the_way(Who::Machine(j))));
                j != i && gap() < MACHINE_ROOM && there(Who::Machine(j))
            }),
        }
    }

    /// Somebody has already stopped and turned round (for pictures).
    pub fn settle(&mut self, who: Who, feet: Vec3, now: f32, deeds: Deeds) {
        self.now = now;
        if let Some((pos, _)) = self.place(who, now, deeds) {
            self.manners.insert(who, Manner { pause: 1.0, turned: 1.0, toward: yaw_to(pos, feet), ..self.manner(who) });
        }
    }

    /// Where the player's feet have to be to stay out of everybody, each in turn. `free` says where one can stand.
    pub fn make_room(&self, feet: Vec3, now: f32, deeds: Deeds, free: impl Fn(Vec2) -> bool) -> Vec3 {
        let mut at = flat(feet);
        for (who, pos) in self.near(feet, ELBOW_ROOM.max(BUMPER_ROOM), now, deeds) {
            let room = if matches!(who, Who::Machine(_)) { BUMPER_ROOM } else { ELBOW_ROOM };
            let away = at - flat(pos);
            let to = flat(pos) + away.normalize_or(Vec2::Y) * room;
            if away.length() < room && free(to) {
                at = to;
            }
        }
        Vec3::new(at.x, feet.y, at.y)
    }
}
