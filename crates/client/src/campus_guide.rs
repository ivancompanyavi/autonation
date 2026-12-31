//! What the interface says about the campus's areas: their names on the map, and the way to one that was just
//! bought (`guidance` says when).

use autonation_sim::Entity;
use autonation_sim::areas::owns_area;
use autonation_sim::cash::money;
use autonation_sim::config::AREAS;
use autonation_sim::inspect::{UpgradeStatus, UpgradeView, research_view};
use glam::Vec3;

use crate::errands;
use crate::game::{Game, View};
use crate::hud::Tone;
use crate::lobby;
use crate::models::CELL;
use crate::place::{corner, floor_of, level_at};
use crate::shop;

/// The way to an area that was just bought, and what joins it to the rest.
pub(crate) fn way_to(id: &str) -> &'static str {
    match id {
        "office-hall" => "The shutters by the car are up. Belts and lines cross into the hall on the floor, through the gates.",
        "second-floor" => "Take the stairs along the hall's north wall. A belt lift carries items between the floors, and risers carry power and compute.",
        "annex" => "Walk over the glass bridge from the second floor's east wall. Belt bridges and trunk lines cross beside it.",
        "data-center" => "It is south of the yard, through the hall's south gates. Servers in it compute twice as much for the same power. Trunk lines bring it power and take its compute back.",
        "campus-yard" => "The hoarding is down. Belts and lines reach the yard through the hall's south gates.",
        _ => "",
    }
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
pub fn labels(g: &mut Game) -> Vec<AreaLabel> {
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
    if level == 0 {
        out.extend(shop::labels(g));
        out.extend(errands::labels(g));
        out.extend(lobby::label(g));
    }
    out
}
