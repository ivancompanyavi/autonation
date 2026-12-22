//! What the player sees while the game gets ready: how far it is, and what the company says it is doing.

use crate::version;

pub const TITLE: &str = "Autonation";

/// Said in turn, a few seconds each. They are about the company, not about files.
const LINES: [&str; 12] = [
    "Telling the investors it is almost ready",
    "Rounding up the valuation",
    "Teaching the robots to look busy",
    "Hiding the humans from the pitch deck",
    "Asking the model if it is ready. It says yes",
    "Asking again",
    "Watering the plastic plants",
    "Renaming the bugs to features",
    "Warming up the graphics cards. All of them",
    "Replacing \"if\" with \"AI\"",
    "Printing \"Our people are our strength\"",
    "Opening the garage door",
];
/// Seconds that each stays up.
const READ: f32 = 2.5;

/// How much is there: what the adapter counts while it loads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Progress {
    /// models with their pictures, and how many there are
    pub models: usize,
    pub all: usize,
    /// everything is loaded, and the first frames are being prepared for the graphics card
    pub warming_up: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LoadingScreen {
    pub title: &'static str,
    pub says: &'static str,
    /// 0..1
    pub share: f32,
    /// the files are there, only the first frames are missing
    pub warming_up: bool,
    pub version: String,
}

/// How much of the bar the files are; the rest is the first frames.
const FILES: f32 = 0.85;

/// The screen after `seconds` of loading. `seed` picks where the lines start, so they differ from one time to the next.
pub fn loading_screen(p: Progress, seconds: f32, seed: usize) -> LoadingScreen {
    let files = if p.all == 0 { 0.0 } else { p.models as f32 / p.all as f32 };
    let turn = seed.wrapping_add((seconds / READ) as usize) % LINES.len();
    LoadingScreen {
        title: TITLE,
        says: LINES[turn],
        share: if p.warming_up { FILES + (1.0 - FILES) / 2.0 } else { files * FILES },
        warming_up: p.warming_up,
        version: version(),
    }
}

#[test]
fn the_bar_only_goes_forward() {
    let at = |models, warming_up| loading_screen(Progress { models, all: 200, warming_up }, 0.0, 0).share;
    assert_eq!(at(0, false), 0.0);
    assert!(at(100, false) > at(50, false));
    assert!(at(200, true) > at(200, false) && at(200, true) < 1.0);
    assert_eq!(loading_screen(Progress::default(), 0.0, 0).share, 0.0);
}

#[test]
fn every_line_gets_its_turn_and_fits() {
    let said: std::collections::HashSet<_> = (0..LINES.len()).map(|i| loading_screen(Progress::default(), i as f32 * READ + 0.1, 5).says).collect();
    assert_eq!(said.len(), LINES.len());
    assert!(LINES.iter().all(|l| l.len() < 60));
}
