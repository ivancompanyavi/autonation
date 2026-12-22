//! What the interface says about the campus's areas: their names on the map, the word that one is for sale,
//! and how to get to one that was just bought.

use autonation_sim::Entity;
use autonation_sim::areas::{area_at, areas_for_sale, owns_area};
use autonation_sim::cash::{charges, money};
use autonation_sim::config::{AREAS, AreaDef};
use autonation_sim::inspect::{UpgradeStatus, UpgradeView, research_view};
use glam::Vec3;

use crate::game::{Game, View};
use crate::hud::{Note, Tone};
use crate::models::CELL;
use crate::place::{corner, floor_of, level_at};
use crate::room;

/// What to say about an area: why to buy it, and the way there once it is ours.
fn words(id: &str) -> (&'static str, &'static str) {
    match id {
        "office-hall" => (
            "The hall next door is to let: twice the Garage, through the east gate.",
            "The shutters by the car are up. Belts and lines cross into the hall on the floor, through the gates.",
        ),
        "second-floor" => (
            "There is a whole floor over the office hall. Belt lifts and risers connect it.",
            "Take the stairs along the hall's north wall. A belt lift carries items between the floors, and risers carry power and compute.",
        ),
        "annex" => (
            "The building across the glass bridge is free. Bridges and trunk lines reach it.",
            "Walk over the glass bridge from the second floor's east wall. Belt bridges and trunk lines cross beside it.",
        ),
        "data-center" => (
            "A data center across the yard: servers in it compute twice as much for the same power.",
            "It is south of the yard, through the hall's south gates. Trunk lines bring it power and take its compute back.",
        ),
        "campus-yard" => (
            "Public companies have a yard. This one is for sale.",
            "The hoarding is down. Belts and lines reach the yard through the hall's south gates.",
        ),
        _ => ("", ""),
    }
}

/// Keys of the hints already dealt with, kept with the tips the player has seen.
fn offer_key(id: &str) -> String {
    format!("offer:{id}")
}

fn way_key(id: &str) -> String {
    format!("way:{id}")
}

fn seen(g: &Game, key: &str) -> bool {
    g.sim.state().tutorial.tips_seen.iter().any(|k| k == key)
}

/// The area the game suggests to buy, until the player has looked at it in Research...
fn offered(g: &Game) -> Option<&'static AreaDef> {
    areas_for_sale(g.sim.state()).into_iter().find(|a| !seen(g, &offer_key(a.id)))
}

/// ...and the one just bought, until they have been there.
fn unvisited(g: &Game) -> Option<&'static AreaDef> {
    let st = g.sim.state();
    let new = |a: &&AreaDef| a.for_sale && owns_area(st, a) && !seen(g, &way_key(a.id));
    if charges(st) && st.campus { AREAS.iter().find(new) } else { None }
}

pub(crate) fn note(g: &mut Game) -> Option<Note> {
    if let Some(a) = unvisited(g) {
        return Some(Note { title: format!("New: {}", a.name), text: words(a.id).1.into(), ..Note::default() });
    }
    let a = offered(g)?;
    let price = sale(g, a.id).map(|u| money(u.price)).unwrap_or_default();
    let how = if g.touch { "Open Research to buy it" } else { "Tab: buy it in Research" };
    Some(Note { title: "Room to grow".into(), text: format!("{} {how}, for {price}.", words(a.id).0), ..Note::default() })
}

/// The hints that what the player does now answers.
pub(crate) fn answered(g: &Game, research_open: bool) -> Vec<String> {
    let mut out = Vec::new();
    if research_open {
        out.extend(offered(g).map(|a| offer_key(a.id)));
    }
    if let Some(a) = unvisited(g) {
        let feet = g.player.feet;
        let there = match room::room_at(feet + Vec3::Y) {
            Some(i) => room::campus().rooms[i].area.id == a.id,
            None => crate::place::cell_at(feet).and_then(|(x, y)| area_at(x, y)).is_some_and(|at| at.id == a.id),
        };
        if g.view == View::Walk && there {
            out.push(way_key(a.id));
        }
    }
    out
}

fn sale(g: &mut Game, id: &str) -> Option<UpgradeView> {
    research_view(g.sim.world()).upgrades.into_iter().find(|u| u.id == id)
}

/// A name on the map.
#[derive(Clone, Debug, PartialEq)]
pub struct AreaLabel {
    pub name: String,
    pub detail: String,
    pub tone: Tone,
    /// where in the world it hangs
    pub at: Vec3,
}

/// Name of a storey, as the map shows it.
pub fn storey_name(level: i32) -> &'static str {
    if level == 0 { "Ground floor" } else { "Upper floor" }
}

/// The areas of the storey on the map: ours and how much stands there, or what they cost and from when.
pub(crate) fn labels(g: &mut Game) -> Vec<AreaLabel> {
    if g.view != View::Overhead || !g.sim.state().campus {
        return Vec::new();
    }
    let level = level_at(g.overhead.focus.y);
    let mut out = Vec::new();
    for a in AREAS.iter().filter(|a| a.level == level) {
        let (detail, tone) = if owns_area(g.sim.state(), a) {
            let there = g.sim.state().entities.values().filter(|e| matches!(e, Entity::Machine(_)) && a.contains(e.x(), e.y())).count();
            let words = match there {
                0 => "Empty".into(),
                1 => "1 building".into(),
                n => format!("{n} buildings"),
            };
            (words, Tone::Good)
        } else {
            match sale(g, a.id) {
                Some(u) if u.status == UpgradeStatus::Available => (format!("For sale: {}", money(u.price)), Tone::Warn),
                Some(u) => (format!("{}, from {}", money(u.price), u.round), Tone::Plain),
                None => (String::new(), Tone::Plain),
            }
        };
        let north = corner(a.x, a.row());
        let at = Vec3::new(north.x + a.width as f32 * CELL / 2.0, floor_of(level), north.z - 2.0);
        out.push(AreaLabel { name: a.name.to_string(), detail, tone, at });
    }
    out
}
