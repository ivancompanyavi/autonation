//! Conversations: walk up to somebody, press a key, read what they say and choose what to ask. What everybody
//! has to say is in `cast`; this finds who the player is looking at, picks the talk that fits the moment (the
//! round, whether they have met, how far a job is) and keeps track of what was asked.
//!
//! The words are written, not made up by a model: the game works offline and says the same to everyone.

use std::sync::OnceLock;

use autonation_sim::ActionKind;
use autonation_sim::cash::money;
use autonation_sim::clients::has_order;
use autonation_sim::config::{Level, client};
use autonation_sim::jobs::{JobStage, job_view};
use autonation_sim::staff::name_of;
use autonation_sim::upgrades::ready_to_pitch;
use glam::{Vec2, Vec3};

use crate::cast::{self, Character};
use crate::crowd::{Who, yaw_to};
use crate::errands;
use crate::faces::{self, Face};
use crate::game::{Command, Game, Panel, View};
use crate::hud::Button;
use crate::keys::Bind;
use crate::room;

/// Metres from which one can talk to somebody on the same pavement, and to somebody at the back of a shop: one
/// can't get any nearer to them than its window.
pub const REACH: f32 = 3.0;
pub const REACH_INSIDE: f32 = 5.0;
/// How far beside somebody the crosshair may be.
const WIDTH: f32 = 0.45;
/// How tall people are to the crosshair.
const TALL: f32 = 1.95;
/// The share of the way to somebody's face that the player's head turns in a second, about.
const HEAD_TURN: f32 = 7.0;
/// Where a face is, over the feet.
const FACE: f32 = 1.55;
const CHEST: f32 = 1.15;

/// When a talk is the one to have. All its conditions have to hold.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum If {
    /// so many funding rounds have closed: from the first number to the second
    Rounds(u8, u8),
    /// the two have never talked
    First,
    /// a shop's job (`autonation_sim::jobs`) is this far
    Job(&'static str, JobStage),
    /// that shop has this tenant (`room::When::Tenant`)
    Tenant(&'static str, u8),
    /// a shop's job is at this step of its brief, counted from 0
    Step(&'static str, usize),
    /// the first room stands empty, and Mr Hire has somebody for it (`errands`)
    Recruits,
    /// he has people of a level that we have not met yet
    Introduces(Level),
    /// this client has an order for us that nobody has taken
    Order(&'static str),
    /// everything that the round's pitch asks for is there
    Pitch,
}

/// What a conversation can set going.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Deed {
    TakeJob(&'static str),
    HandOver(&'static str),
    /// a junior for the first post
    Hire,
    /// people of this level can be hired from the campus from now on
    Meet(Level),
    TakeOrder(&'static str),
    Pitch,
}

impl Deed {
    /// A round that closes changes who is in the street: it waits until the last word is said.
    fn waits(self) -> bool {
        self == Deed::Pitch
    }
}

/// Something the player can say, and what comes of it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Reply(pub &'static str, pub Then);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Then {
    /// they answer, and the player can say one of these; with none, the questions of the start that are left
    Say(&'static str, &'static [Reply]),
    /// they answer, and that was their last word: the player can only take leave
    End(&'static str),
    /// it is agreed: this happens, they say so, and that was the talk
    Do(Deed, &'static str),
}

/// One conversation: when it is had, how it opens, and what the player can say to that. In the words, `{company}` is the player's company; with a `Job` among the
/// conditions, `{asks}` is what the shop wants now and `{does}` what its line does (a whole sentence when
/// that is nothing, so quote it). With an `Order`: `{order}` is what the client wants ("deliver 40 AI features") and
/// `{pays}` what for ("$300 a minute"); with `Recruits` or `Introduces`, `{price}` is what somebody costs and `{who}`
/// the next one; with a `Pitch`, `{round}` is the round it closes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Talk {
    pub when: &'static [If],
    pub says: &'static str,
    pub replies: &'static [Reply],
    /// how the player takes leave: always there, whatever was said before it
    pub bye: &'static str,
    /// what they say when this talk came to an end before; empty, when it can be had again
    pub again: &'static str,
}

/// A conversation under way.
#[derive(Clone, Debug, PartialEq)]
pub struct Talking {
    pub who: Who,
    talk: &'static Talk,
    says: &'static str,
    replies: Vec<&'static Reply>,
    /// what was asked of the talk's first questions
    asked: Vec<&'static str>,
    /// seconds since they began to say it
    since: f32,
    /// all is said
    over: bool,
    /// names and numbers as they were when it began, for the words in braces
    facts: Vec<(&'static str, String)>,
    /// what was agreed, for when they have taken leave
    agreed: Option<Deed>,
}

/// The conversation as it is on screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Conversation {
    pub name: String,
    pub role: String,
    pub says: String,
    pub replies: Vec<Button>,
}

/// Who somebody is.
pub fn character(who: Who) -> Option<&'static Character> {
    match who {
        Who::Passer(i) => Some(cast::at(crate::row::spot(i))),
        Who::Machine(_) => None,
    }
}

fn met(c: &Character) -> String {
    format!("met:{}", c.id)
}

/// Remembers that a talk came to its end.
fn had(c: &Character, talk: &Talk) -> String {
    let n = c.talks.iter().position(|t| t == talk).expect("one of theirs");
    format!("talk:{}:{n}", c.id)
}

fn holds(g: &mut Game, c: &Character, cond: If) -> bool {
    match cond {
        If::Rounds(from, to) => (from..=to).contains(&room::rounds_closed(g.sim.state())),
        If::First => !g.sim.state().tutorial.tips_seen.contains(&met(c)),
        If::Job(id, stage) => g.back_rooms && job_view(g.sim.world(), id).is_some_and(|j| j.stage == stage),
        If::Tenant(id, n) => g.deeds().holds(room::When::Tenant(id, n)),
        If::Recruits => errands::recruits(g),
        If::Introduces(level) => errands::introduces(g, level),
        If::Order(id) => errands::on(g) && errands::knows(g, Level::Junior) && client(id).is_some_and(|c| has_order(g.sim.state(), c)),
        If::Pitch => errands::on(g) && ready_to_pitch(g.sim.state()).is_some(),
        If::Step(id, step) => job_view(g.sim.world(), id).is_some_and(|j| j.step == step),
    }
}

/// The names and numbers that go with what a talk is about.
fn facts(g: &Game, talk: &Talk) -> Vec<(&'static str, String)> {
    let st = g.sim.state();
    let person = |level: Level| vec![("{price}", money(level.def().price)), ("{who}", name_of(st.hired).to_string())];
    let of = |cond: &If| match *cond {
        If::Recruits => person(Level::Junior),
        If::Introduces(level) => person(level),
        If::Order(id) => client(id).map_or(vec![], |c| {
            let order = c.asks[..1].to_lowercase() + &c.asks[1..];
            vec![("{order}", order), ("{pays}", format!("{} a minute", money(c.pays)))]
        }),
        If::Pitch => ready_to_pitch(st).map_or(vec![], |m| vec![("{round}", m.round.to_string())]),
        _ => vec![],
    };
    talk.when.iter().flat_map(of).collect()
}

/// What somebody would talk about now: the first of their talks whose conditions hold.
pub fn topic(g: &mut Game, c: &'static Character) -> Option<&'static Talk> {
    c.talks.iter().find(|t| t.when.iter().all(|&cond| holds(g, c, cond)))
}

impl Talking {
    fn with(who: Who, talk: &'static Talk) -> Talking {
        Talking { who, talk, says: talk.says, replies: talk.replies.iter().collect(), asked: Vec::new(), since: 0.0, over: false, facts: Vec::new(), agreed: None }
    }

    /// They have talked about this: a word in passing.
    fn once_more(who: Who, talk: &'static Talk) -> Talking {
        Talking { says: talk.again, replies: Vec::new(), ..Talking::with(who, talk) }
    }

    /// The player says something. What it sets going, if anything.
    fn answer(&mut self, i: usize) -> Option<Deed> {
        let Some(&Reply(text, then)) = self.replies.get(i).copied() else {
            self.over = true;
            return None;
        };
        self.asked.push(text);
        self.since = 0.0;
        match then {
            Then::Say(says, []) => {
                self.says = says;
                self.replies = self.talk.replies.iter().filter(|r| !self.asked.contains(&r.0)).collect();
                None
            }
            Then::Say(says, replies) => {
                self.says = says;
                self.replies = replies.iter().collect();
                None
            }
            Then::End(says) => {
                self.says = says;
                self.replies.clear();
                None
            }
            Then::Do(deed, says) => {
                self.says = says;
                self.replies.clear();
                Some(deed)
            }
        }
    }
}

impl Talking {
    pub fn talk(&self) -> &'static Talk {
        self.talk
    }

    /// What the player can say to that, but for goodbye.
    pub fn replies(&self) -> &[&'static Reply] {
        &self.replies
    }
}

// ------------------------------------------------------------------ in the game

/// Whom the crosshair is on, near enough to talk to.
pub(crate) fn aimed(g: &Game) -> Option<Who> {
    if g.view != View::Walk {
        return None;
    }
    let (eye, dir) = (g.player.eye(), g.player.forward());
    let flat = Vec2::new(dir.x, dir.z);
    let slope = dir.y / flat.length().max(1e-3);
    let ahead = flat.normalize_or_zero();
    let near = g.crowd.near(g.player.feet, REACH_INSIDE, g.now(), g.deeds());
    let hit = near.into_iter().filter(|(who, _)| character(*who).is_some()).filter_map(|(who, at)| {
        let to = Vec2::new(at.x - eye.x, at.z - eye.z);
        let along = to.dot(ahead);
        let height = eye.y + slope * along - at.y;
        let reach = if inside(g, at) { REACH_INSIDE } else { REACH };
        (along > 0.0 && along < reach && (to - ahead * along).length() < WIDTH && (0.0..TALL).contains(&height) && in_view(g, eye, at)).then_some((who, along))
    });
    hit.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(who, _)| who)
}

fn holds_point(b: &room::Block, p: Vec3) -> bool {
    p.cmpge(b.lo).all() && p.cmple(b.hi).all()
}

/// Does somebody stand where the player can't go, in a shop or a truck?
fn inside(g: &Game, feet: Vec3) -> bool {
    let deeds = g.deeds();
    room::campus().blocks.iter().any(|b| holds_point(b, feet + Vec3::Y * 0.5) && deeds.holds(b.when))
}

/// Is nothing in the way between an eye and somebody's face? What somebody stands in themselves, their counter or
/// the window of their shop, is not.
fn in_view(g: &Game, eye: Vec3, feet: Vec3) -> bool {
    let (deeds, face) = (g.deeds(), feet + Vec3::Y * FACE);
    let between = |b: &&room::Block| deeds.holds(b.when) && !holds_point(b, feet + Vec3::Y * 0.5);
    let near: Vec<_> = room::campus().blocks.iter().filter(|b| b.lo.cmple(eye.max(face)).all() && b.hi.cmpge(eye.min(face)).all()).filter(between).collect();
    (1..16).map(|k| eye.lerp(face, k as f32 / 16.0)).all(|p| !near.iter().any(|b| holds_point(b, p)))
}

/// Begin to talk to somebody. False when they have nothing to say.
pub(crate) fn begin(g: &mut Game, who: Who) -> bool {
    let Some(c) = character(who) else { return false };
    let Some(talk) = topic(g, c) else { return false };
    let done = !talk.again.is_empty() && g.sim.state().tutorial.tips_seen.contains(&had(c, talk));
    let t = if done { Talking::once_more(who, talk) } else { Talking::with(who, talk) };
    g.talking = Some(Talking { facts: facts(g, talk), ..t });
    g.panel = Some(Panel::Talk);
    let tip = met(c);
    if !g.sim.state().tutorial.tips_seen.contains(&tip) {
        g.queue(ActionKind::DismissTip { tip });
    }
    true
}

/// The player says the reply with this number; one past the last takes leave.
pub(crate) fn answer(g: &mut Game, i: usize) {
    let Some(t) = &mut g.talking else { return };
    if i > t.replies.len() {
        return;
    }
    let mut deed = t.answer(i);
    if deed.is_some_and(Deed::waits) {
        t.agreed = deed.take();
    }
    // all that can be said to this is goodbye, or it was
    let (who, talk, ended) = (t.who, t.talk, t.replies.is_empty());
    if t.over {
        g.panel = None;
    }
    if let Some(tip) = character(who).filter(|_| ended && !talk.again.is_empty()).map(|c| had(c, talk)) {
        if !g.sim.state().tutorial.tips_seen.contains(&tip) {
            g.queue(ActionKind::DismissTip { tip });
        }
    }
    if let Some(deed) = deed {
        errands::perform(g, deed);
    }
}

/// Every frame: people stop, wait and turn round, and whoever talks looks at the other.
pub(crate) fn follow(g: &mut Game, dt: f32) {
    let (now, deeds, feet) = (g.now(), g.deeds(), g.player.feet);
    // another window opened over it, or a round closed and took them away
    let who = g.talking.as_ref().map(|t| t.who).filter(|&who| g.panel == Some(Panel::Talk) && g.crowd.place(who, now, deeds).is_some());
    if who.is_none() {
        if let Some(deed) = g.talking.take().and_then(|t| t.agreed) {
            errands::perform(g, deed);
        }
        if g.panel == Some(Panel::Talk) {
            g.panel = None;
        }
    }
    if let Some(t) = &mut g.talking {
        t.since += dt;
    }
    g.crowd.step(dt, now, deeds, feet, who);
    if let Some((pos, _)) = who.and_then(|who| g.crowd.place(who, now, deeds)) {
        look_at(g, pos, 1.0 - (-HEAD_TURN * dt).exp());
    }
}

/// The face of somebody now: they blink, and whoever talks moves their lips to the words.
pub fn face(g: &Game, who: Who) -> Face {
    let (Who::Passer(seed) | Who::Machine(seed)) = who;
    let words = g.talking.as_ref().filter(|t| t.who == who).map(|t| (t.says, t.since));
    faces::face(g.now(), seed as f32, words)
}

/// Turn the player's head part of the way to somebody. A little under the face, which then stands clear of the
/// words at the bottom of the screen.
fn look_at(g: &mut Game, feet: Vec3, share: f32) {
    use std::f32::consts::{PI, TAU};
    let to = feet + Vec3::Y * CHEST - g.player.eye();
    let pitch = to.y.atan2(Vec2::new(to.x, to.z).length());
    let off = (yaw_to(g.player.feet, feet) - g.player.yaw + PI).rem_euclid(TAU) - PI;
    g.player.yaw += off * share;
    g.player.pitch += (pitch - g.player.pitch) * share;
}

/// Stand in front of somebody and talk to them, both turned to each other already: for pictures and tests.
pub fn meet(g: &mut Game, who: Who) -> bool {
    let (now, deeds) = (g.now(), g.deeds());
    if !begin(g, who) {
        return false;
    }
    let feet = g.player.feet;
    g.crowd.settle(who, feet, now, deeds);
    if let Some((pos, _)) = g.crowd.place(who, now, deeds) {
        look_at(g, pos, 1.0);
    }
    if let Some(t) = &mut g.talking {
        // in the middle of a word
        t.since = 0.6;
    }
    true
}

// ------------------------------------------------------------------ who has something for us

/// The exclamation mark over somebody's head.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mark {
    /// its lowest point
    pub pos: Vec3,
    /// it always shows its front
    pub yaw: f32,
    pub scale: f32,
}

/// How high over the feet it floats, how far it bobs up and down, and how often (radians a second).
const MARK_HEIGHT: f32 = 1.92;
const MARK_BOB: f32 = 0.04;
const MARK_PACE: f32 = 2.6;
/// From this far on (metres) it grows, to be found from the gate, up to so many times its size.
const MARK_NEAR: f32 = 10.0;
const MARK_LARGEST: f32 = 2.5;

/// What can be agreed on in this talk.
pub(crate) fn deed_of(replies: &[Reply]) -> Option<Deed> {
    replies.iter().find_map(|Reply(_, then)| match then {
        Then::Do(deed, _) => Some(*deed),
        Then::Say(_, more) => deed_of(more),
        Then::End(_) => None,
    })
}

fn agrees(replies: &[Reply]) -> bool {
    deed_of(replies).is_some()
}

/// Everybody who ever has something to agree on: a job to give, somebody to hire, an order, a pitch.
pub fn givers() -> Vec<Who> {
    let gives = |who: &Who| character(*who).is_some_and(|c| c.talks.iter().any(|t| agrees(t.replies)));
    (0..crate::row::people_count()).map(Who::Passer).filter(gives).collect()
}

/// The mark over this person, while what they would talk about now can be agreed on. Not on the map, which has
/// words for it, and not while they are talking.
pub fn mark(g: &mut Game, who: Who) -> Option<Mark> {
    let eye = g.camera().0;
    if g.view != View::Walk || !crate::row::in_sight(eye) || g.talking.as_ref().is_some_and(|t| t.who == who) {
        return None;
    }
    let (now, deeds) = (g.now(), g.deeds());
    let feet = g.crowd.place(who, now, deeds)?.0;
    topic(g, character(who)?).filter(|t| agrees(t.replies))?;
    Some(Mark {
        pos: feet + Vec3::Y * (MARK_HEIGHT + MARK_BOB * (now * MARK_PACE).sin()),
        yaw: yaw_to(feet, eye),
        scale: (eye.distance(feet) / MARK_NEAR).clamp(1.0, MARK_LARGEST),
    })
}

// ------------------------------------------------------------------ on screen

/// What the crosshair says of somebody.
pub(crate) fn prompt(c: &Character) -> String {
    format!("Talk to {}, {}", c.name, c.role)
}

pub(crate) fn conversation(g: &mut Game) -> Option<Conversation> {
    let t = g.talking.clone().filter(|_| g.panel == Some(Panel::Talk))?;
    let c = character(t.who)?;
    let job = t.talk.when.iter().find_map(|w| if let If::Job(id, _) = w { job_view(g.sim.world(), id) } else { None });
    let company = g.company.name.clone();
    let fill = |text: &str| {
        let text = t.facts.iter().fold(text.replace("{company}", &company), |text, (word, is)| text.replace(word, is));
        match &job {
            Some(j) => text.replace("{asks}", &j.asks).replace("{does}", &j.does),
            None => text,
        }
    };
    let words = t.replies.iter().map(|r| fill(r.0)).chain([fill(t.talk.bye)]);
    let replies = words
        .enumerate()
        .map(|(i, text)| {
            let key = Bind::slot(i + 1).filter(|_| !g.touch).map(|b| g.settings.keys.cap(b)).unwrap_or_default();
            Button { key, ..Button::new(text, Command::Answer(i)) }
        })
        .collect();
    Some(Conversation { name: c.name.into(), role: c.role.into(), says: fill(t.says), replies })
}

/// Everything anybody can say, with who says it: for tests.
pub fn all_words() -> &'static [(&'static str, &'static str)] {
    static WORDS: OnceLock<Vec<(&'static str, &'static str)>> = OnceLock::new();
    WORDS.get_or_init(|| cast::CAST.iter().flat_map(|c| c.talks.iter().flat_map(words).map(|words| (c.id, words))).collect())
}

/// What they say in one talk.
pub fn words(talk: &'static Talk) -> Vec<&'static str> {
    fn of(replies: &'static [Reply], out: &mut Vec<&'static str>) {
        for Reply(_, then) in replies {
            match then {
                Then::Say(says, more) => {
                    out.push(says);
                    of(more, out);
                }
                Then::End(says) | Then::Do(_, says) => out.push(says),
            }
        }
    }
    let mut out = vec![talk.says];
    of(talk.replies, &mut out);
    out.extend(Some(talk.again).filter(|a| !a.is_empty()));
    out
}
