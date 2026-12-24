//! The founder's gear: what the player carries, one thing a round. What each one costs and whether it is ours is
//! the sim's business; what it does is about moving, seeing and building, so it is here.
//!
//! - long tape: belts and lines are led from twice as far away;
//! - scooter: rides twice as fast as one runs;
//! - laptop: opens the panel of any building from anywhere;
//! - copy machine: lays a whole line again (`autonation_sim::copies`);
//! - drone: the map can be built on;
//! - company car: goes to any stop on the ground without walking.

use autonation_sim::{Entity, MachineType};
use autonation_sim::areas::area_at;
use autonation_sim::cash::money;
use autonation_sim::copies::{Copy, copy_from, copy_view};
use autonation_sim::entities::{entity_name, size_of};
use autonation_sim::inspect::machine_status;
use autonation_sim::jobs::job_at;
use autonation_sim::recipes::recipe_of;
use autonation_sim::stock::owns_gear;
use glam::{Vec2, Vec3};

use crate::game::{Command, Game, Panel, REACH, View};
use crate::hud::{Button, Section, Tone, tone_of};
use crate::icons::Icon;
use crate::lobby;
use crate::models::Placed;
use crate::player::{Player, RADIUS};
use crate::room::{self, Deeds, When};
use crate::row;
use crate::scene::footprint_centre;
use crate::shop;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gear {
    LongTape,
    Scooter,
    Laptop,
    CopyMachine,
    Drone,
    CompanyCar,
}

impl Gear {
    /// In the order of the rounds that offer them.
    pub const ALL: [Gear; 6] = [Gear::LongTape, Gear::Scooter, Gear::Laptop, Gear::CopyMachine, Gear::Drone, Gear::CompanyCar];

    /// What the sim knows it by.
    pub fn id(self) -> &'static str {
        match self {
            Gear::LongTape => "long-tape",
            Gear::Scooter => "scooter",
            Gear::Laptop => "laptop",
            Gear::CopyMachine => "copy-machine",
            Gear::Drone => "drone",
            Gear::CompanyCar => "company-car",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Gear::LongTape => "long tape",
            Gear::Scooter => "scooter",
            Gear::Laptop => "laptop",
            Gear::CopyMachine => "copy machine",
            Gear::Drone => "drone",
            Gear::CompanyCar => "company car",
        }
    }
}

/// Is it the player's? The one place that is asked. A company buys it with stock options, a sandbox has all of it.
pub fn owns(g: &Game, gear: Gear) -> bool {
    owns_gear(g.sim.state(), gear.id())
}

/// How far the crosshair reaches with what is in hand, in metres.
pub(crate) fn reach(g: &Game) -> f32 {
    if g.hand.is_some_and(crate::game::is_run) && owns(g, Gear::LongTape) { 2.0 * REACH } else { REACH }
}

/// Can one point at things and build: on foot, or over the map with the drone?
pub fn at_work(g: &Game) -> bool {
    g.view == View::Walk || owns(g, Gear::Drone)
}

/// A key asks for one of them.
pub(crate) fn take(g: &mut Game, gear: Gear) {
    if !owns(g, gear) {
        return g.refuse(format!("You don't own a {} yet", gear.name()));
    }
    match gear {
        Gear::Scooter if g.riding => g.riding = false,
        Gear::Scooter if g.view != View::Walk => {}
        Gear::Scooter if shop::room_at(g.player.feet).is_some() => g.refuse("No scooters in the back room".into()),
        Gear::Scooter => g.riding = true,
        Gear::Laptop => g.toggle(Panel::Laptop),
        Gear::CompanyCar => g.toggle(Panel::Car),
        Gear::CopyMachine if at_work(g) => {
            let on = g.copier.is_none();
            g.hold(None);
            g.panel = None;
            g.copier = on.then_some(Copier::Ready);
        }
        // these two are used by themselves
        Gear::CopyMachine | Gear::LongTape | Gear::Drone => {}
    }
}

// ------------------------------------------------------------------ scooter

pub const SCOOTER: &str = "models/gear_scooter.gltf";

/// The scooter under the player's feet, while they ride it.
pub fn scooter(g: &Game) -> Option<Placed> {
    let ahead = Vec3::new(-g.player.yaw.sin(), 0.0, -g.player.yaw.cos());
    (g.riding && g.view == View::Walk).then(|| Placed { file: SCOOTER, pos: g.player.feet + ahead * 0.6, yaw: g.player.yaw })
}

// ------------------------------------------------------------------ laptop

pub const LAPTOP_TITLE: &str = "Laptop";
pub const CAR_TITLE: &str = "Company car";

/// Every building there is: first the ones that need somebody, then the rest, area by area and the nearest first.
/// What it is set to is part of its name.
pub(crate) fn laptop(g: &mut Game) -> Vec<Section> {
    let here = g.player.feet;
    let mut all: Vec<(u32, f32, String, &'static str)> = g
        .sim
        .state()
        .entities
        .values()
        .filter_map(Entity::as_machine)
        .map(|m| {
            let at = footprint_centre(m.x, m.y, size_of(m.ty.into()));
            let place = area_at(m.x, m.y).map(|a| a.name).or(job_at(m.x, m.y).map(|j| j.room.name)).unwrap_or("Outside");
            (m.id, at.distance(here), recipe_of(m).map_or(entity_name(m.ty.into()).to_string(), |r| format!("{}: {}", entity_name(m.ty.into()), r.name)), place)
        })
        .collect();
    // trashes come last: nobody looks for one, and there are a lot of them
    let trash = |id: u32| g.sim.state().machine(id).is_some_and(|m| m.ty == MachineType::Trash);
    all.sort_by(|a, b| trash(a.0).cmp(&trash(b.0)).then(a.1.total_cmp(&b.1)).then(a.0.cmp(&b.0)));
    let mut stopped = Vec::new();
    let mut areas: Vec<(&'static str, Vec<Button>)> = Vec::new();
    for (id, away, name, place) in all {
        let Some(status) = machine_status(g.sim.world(), id) else { continue };
        let ty = g.sim.state().entities[&id].ty();
        let away = format!("{} m away", away.round());
        let card = Button { icon: Some(Icon::Type(ty)), detail: away.clone(), ..Button::new(name, Command::OpenMachine(id)) };
        if status.alert {
            stopped.push(Button { detail: format!("{place}, {away}. {}", status.message), badge: "Stopped".into(), badge_tone: tone_of(&status), ..card });
            continue;
        }
        match areas.iter_mut().find(|a| a.0 == place) {
            Some(a) => a.1.push(card),
            None => areas.push((place, vec![card])),
        }
    }
    let mut out = Vec::new();
    if !stopped.is_empty() {
        out.push(Section { title: "Somebody should look at these".into(), columns: 2, buttons: stopped });
    }
    out.extend(areas.into_iter().map(|(area, buttons)| Section { title: area.into(), columns: 4, buttons }));
    if out.is_empty() {
        out.push(Section { title: "Nothing is built yet, so there is nothing to look at".into(), columns: 1, buttons: vec![] });
    }
    out
}

// ------------------------------------------------------------------ company car

/// Somewhere the car stops: what it is called, where one gets out, which way one looks, and from when.
struct Stop {
    name: &'static str,
    about: &'static str,
    feet: Vec3,
    yaw: f32,
    when: When,
}

fn stops() -> Vec<Stop> {
    use std::f32::consts::{FRAC_PI_2, PI};
    let stop = |name, about, x: f32, z: f32, yaw, when| Stop { name, about, feet: Vec3::new(x, 0.0, z), yaw, when };
    let (home, yaw, _) = room::WELCOME;
    let mut out = vec![
        Stop { name: "Garage", about: "Where it all began", feet: home, yaw, when: When::Always },
        stop("Office hall", "Just inside its south gates", 160.0, 76.0, 0.0, When::Owned("office-hall")),
        stop("Campus yard", "What is left of the lawn", 80.0, 100.0, -FRAC_PI_2, When::Owned("campus-yard")),
        stop("Data center", "At its north gate. Bring a jumper", 92.0, 151.0, PI, When::Owned("data-center")),
        stop("West gate", "The way into town", -8.0, row::MIDDLE, FRAC_PI_2, When::Always),
    ];
    if row::OPEN {
        out.push(stop("Lobby", "See who trusts us so far", lobby::AT.x, lobby::AT.z - 3.0, PI, When::Always));
        out.push(Stop { name: "Hire & Sons", about: "Runway Row, first on the left", feet: row::BEFORE_MR_HIRE, yaw: PI, when: When::Always });
        out.push(stop("The square", "The far end of Runway Row", -101.5, row::MIDDLE - 1.5, FRAC_PI_2, When::Always));
    }
    out
}

/// Where the car can go now, each with its number in the list of all stops.
fn open_stops(deeds: Deeds) -> impl Iterator<Item = (usize, Stop)> {
    stops().into_iter().enumerate().filter(move |(_, s)| deeds.holds(s.when))
}

pub(crate) fn car(g: &Game) -> Vec<Section> {
    let card = |(i, s): (usize, Stop)| Button {
        detail: s.about.into(),
        badge: format!("{} m", s.feet.distance(g.player.feet).round()),
        ..Button::new(s.name, Command::Drive(i))
    };
    vec![Section { title: "Where to? It drives itself, and it has opinions about the route".into(), columns: 3, buttons: open_stops(g.deeds()).map(card).collect() }]
}

/// Is there room for somebody here?
fn can_stand(g: &Game, feet: Vec3) -> bool {
    let at = Vec2::new(feet.x, feet.z);
    !room::blocked(at, feet.y, RADIUS, g.deeds()) && room::within(at, RADIUS) && !crate::player::blocked(at, feet.y, &|x, y| g.solid_at(x, y))
}

/// Get out at a stop.
pub(crate) fn drive(g: &mut Game, i: usize) {
    if !owns(g, Gear::CompanyCar) {
        return;
    }
    let Some((_, s)) = open_stops(g.deeds()).find(|(n, _)| *n == i) else { return };
    // whatever has been built there since, one gets out beside it
    let near = (0..200).map(|i| {
        let (out, turn) = (0.4 * (i as f32).sqrt(), i as f32 * 2.4);
        s.feet + out * Vec3::new(turn.cos(), 0.0, turn.sin())
    });
    let feet = near.into_iter().find(|&p| can_stand(g, p)).unwrap_or(s.feet);
    g.player = Player::at(feet, s.yaw, -0.05);
    g.view = View::Walk;
    g.panel = None;
    g.riding = false;
    g.say(format!("{}. The car parks itself somewhere", s.name));
}

// ------------------------------------------------------------------ copy machine

/// How far the player is with copying.
#[derive(Clone, Debug, PartialEq)]
pub enum Copier {
    /// a click picks the first corner of what to copy
    Ready,
    /// and the next one the corner across from it
    From((i32, i32)),
    /// the copy is in hand: a click lays it, as often as one likes
    Holding(Copy),
}

/// What a click would do with it now: the words, and whether it can be done.
#[derive(Clone, Debug, PartialEq)]
pub struct Copying {
    pub text: String,
    pub ok: bool,
}

/// Point the copier at a cell: which cells show, where a copy would go, and what a click does.
pub(crate) fn aim(g: &mut Game, cell: (i32, i32)) {
    let Some(copier) = g.copier.clone() else { return };
    let (cells, text, ok) = match copier {
        Copier::Ready => (vec![(cell, true)], "Copy from this corner".to_string(), true),
        Copier::From(corner) => match copy_from(g.sim.world(), corner, cell) {
            Ok(copy) => (frame(corner, cell), format!("Copy {}", contents(&copy)), true),
            Err(why) => (vec![(corner, false), (cell, false)], format!("Can't copy this. {why}"), false),
        },
        Copier::Holding(copy) => {
            let at = (cell.0 - copy.width / 2, cell.1 - copy.height / 2);
            let v = copy_view(g.sim.world(), &copy, at.0, at.1);
            g.target.anchor = Some(at);
            let cells = v.cells.iter().map(|c| ((c.x, c.y), c.free)).collect();
            let mut problems = v.problems;
            if stands_on(g, &copy, at) {
                problems.push("You are standing there".into());
            }
            let price = v.price.map(|p| format!(" for {}", money(p))).unwrap_or_default();
            if problems.is_empty() {
                (cells, format!("Lay {}{price}", contents(&copy)), true)
            } else {
                (cells, format!("Can't lay this here. {}", problems.join(". ")), false)
            }
        }
    };
    g.target.cells = cells;
    g.target.blocked = (!ok).then(|| text.clone());
    g.target.copying = Some(Copying { text, ok });
}

/// Would a building of the copy stand on the player?
fn stands_on(g: &Game, copy: &Copy, at: (i32, i32)) -> bool {
    let body = g.player.body_cells();
    copy.pieces.iter().filter(|p| crate::models::solid(p.ty)).any(|p| {
        let (x, y, s) = (at.0 + p.x, at.1 + p.y, size_of(p.ty));
        body.iter().any(|&(bx, by)| (x..x + s).contains(&bx) && (y..y + s).contains(&by))
    })
}

/// The edge of the rectangle between two corners.
fn frame(a: (i32, i32), b: (i32, i32)) -> Vec<((i32, i32), bool)> {
    let (x, y, w, h) = autonation_sim::copies::rectangle(a, b);
    let edge = move |&(cx, cy): &(i32, i32)| cx == x || cy == y || cx == x + w - 1 || cy == y + h - 1;
    (y..y + h).flat_map(|cy| (x..x + w).map(move |cx| (cx, cy))).filter(edge).map(|c| (c, true)).collect()
}

/// "3 buildings, 14 belts and 6 lines"
fn contents(copy: &Copy) -> String {
    let count = |of: fn(&autonation_sim::copies::Piece) -> bool, one: &str| {
        let n = copy.pieces.iter().filter(|p| of(p)).count();
        (n > 0).then(|| format!("{n} {one}{}", if n == 1 { "" } else { "s" }))
    };
    let parts: Vec<String> = [
        count(|p| p.ty.machine().is_some(), "building"),
        count(|p| p.ty.machine().is_none() && !p.ty.is_line(), "belt"),
        count(|p| p.ty.is_line(), "line"),
    ]
    .into_iter()
    .flatten()
    .collect();
    match parts.as_slice() {
        [rest @ .., last] if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        all => all.concat(),
    }
}

/// A click with the copier. Laying is one gesture: `gesture` ties its actions into one undo.
pub(crate) fn click(g: &mut Game, gesture: f64) {
    let (Some(cell), Some(copier), Some(now)) = (g.target.cell, g.copier.clone(), g.target.copying.clone()) else { return };
    if !now.ok {
        return g.refuse(now.text);
    }
    match copier {
        Copier::Ready => g.copier = Some(Copier::From(cell)),
        Copier::From(corner) => {
            if let Ok(copy) = copy_from(g.sim.world(), corner, cell) {
                g.copier = Some(Copier::Holding(copy));
            }
        }
        Copier::Holding(copy) => {
            let Some((x, y)) = g.target.anchor else { return };
            for kind in copy.actions(x, y) {
                g.sim.queue(autonation_sim::Action::grouped(kind, gesture));
            }
        }
    }
}

/// Right click: back to choosing what to copy, and from there put the copier away.
pub(crate) fn call_off(g: &mut Game) {
    g.copier = match g.copier.take() {
        Some(Copier::Ready) | None => None,
        Some(_) => Some(Copier::Ready),
    };
}

// ------------------------------------------------------------------ drone

/// The ray under the pointer on the map, from the camera: `at` is where the pointer is, -1..1 to the right and
/// up, and `aspect` the width of the screen over its height.
pub(crate) fn ray(g: &Game, at: Vec2, aspect: f32) -> (Vec3, Vec3) {
    let (eye, turn) = g.camera();
    let up = (g.fov().to_radians() / 2.0).tan();
    (eye, (turn * Vec3::new(at.x * up * aspect, at.y * up, -1.0)).normalize())
}

/// The tone of what the copier says.
pub(crate) fn tone(c: &Copying) -> Tone {
    if c.ok { Tone::Good } else { Tone::Bad }
}
