//! Start-up options and named viewpoints, so CI can take the same screenshots on every change.
//! The adapter reads `key=value` options from the page URL (web) or `--key=value` arguments.

use glam::{Vec2, Vec3};

use crate::game::{Game, Start, View, bounds_of};
use crate::models::CELL;
use crate::player::{Overhead, Player};

#[derive(Clone, Debug, PartialEq)]
pub struct Params {
    /// how the game starts: tutorial (default), sandbox, sample, garage
    pub start: Start,
    /// ticks to run before the first frame
    pub warmup: u32,
    /// a viewpoint name: the world freezes there for a screenshot
    pub capture: Option<String>,
}

impl Params {
    /// From an option lookup (`scenario`, `seed`, `ticks`, `capture`).
    pub fn read(get: impl Fn(&str) -> Option<String>) -> Params {
        let seed = get("seed").and_then(|s| s.parse().ok()).unwrap_or(1);
        let capture = get("capture");
        let scenario = get("scenario").unwrap_or_else(|| if capture.is_some() { "sample".into() } else { "tutorial".into() });
        let start = Start::from_name(&scenario, seed).unwrap_or(Start::Tutorial(seed));
        let warmup = get("ticks").and_then(|s| s.parse().ok()).unwrap_or(if capture.is_some() { 2400 } else { 0 });
        Params { start, warmup, capture }
    }

    /// Screenshots: no crosshair, help or hotbar on screen.
    pub fn recording(&self) -> bool {
        self.capture.is_some()
    }
}

/// The viewpoints `capture.mjs` takes, in order.
pub const VIEWPOINTS: [&str; 5] = ["line", "copilot", "people", "ship", "map"];

/// Metres from cell coordinates.
fn m(x: f32, y: f32) -> Vec3 {
    Vec3::new(x * CELL, 0.0, y * CELL)
}

/// Put the camera at a named viewpoint (made for the Series A sample line). False if unknown.
pub fn apply_viewpoint(g: &mut Game, name: &str) -> bool {
    let walk = |feet: Vec3, yaw: f32, pitch: f32| (View::Walk, Some(Player::at(feet, yaw, pitch)));
    let (view, player) = match name {
        // From the south end, looking north over the whole line.
        "line" => walk(m(12.0, 14.0), 0.0, -0.08),
        // At the Copilot office: a person and a robot helper at one desk.
        "copilot" => walk(m(6.8, 8.2), 0.15, -0.3),
        // The people's corner: bug bash, coffee and hackathon.
        "people" => walk(m(11.0, 7.6), 0.0, -0.06),
        // Assembler and Ship it.
        "ship" => walk(m(20.0, 10.6), 0.0, -0.05),
        "map" => {
            if let Some((lo, hi)) = bounds_of(&g.sim) {
                g.overhead = Overhead::frame(lo - Vec2::splat(2.0), hi + Vec2::splat(2.0));
            }
            (View::Overhead, None)
        }
        _ => return false,
    };
    g.view = view;
    if let Some(p) = player {
        g.player = p;
    }
    true
}

/// A game set up from the options: started, warmed up and, for a screenshot, frozen in place.
pub fn start(params: &Params) -> Game {
    let mut sim = params.start.sim();
    sim.run(params.warmup);
    let mut g = Game::with_sim(sim);
    if let Some(view) = &params.capture {
        apply_viewpoint(&mut g, view);
        g.frozen = true;
    }
    g
}
