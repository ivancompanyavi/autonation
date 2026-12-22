//! Saved games: three named slots and one autosave, each a file (or a browser entry) of its own.
//!
//! A save is a small head, for the list, and the sim's own state as it serializes itself:
//! `{"format": 2, "head": {...}, "game": {...}}`. Format 1 is everything written before the slots: the bare
//! state, without a head. The state's own upgrades (`Sim::deserialize_on_campus`) take care of what the rules
//! changed since. Bump `FORMAT` when this envelope changes in a way older games can't read, and keep reading
//! the old ones: `tests/saves.rs` loads a save of every phase of the game.

use std::collections::BTreeMap;

use autonation_sim::inspect::current_round;
use autonation_sim::{EntityType, Sim};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use crate::player::Player;

/// The newest save format this game writes and reads.
pub const FORMAT: u32 = 2;
/// How many slots the player has, besides the autosave.
pub const SLOTS: usize = 3;
/// Seconds of play between two autosaves.
pub const AUTOSAVE_SECONDS: f32 = 300.0;
/// Letters in the name of a save.
pub const NAME_LENGTH: usize = 28;

/// Where files go: the browser's local storage, or the player's folder natively. Names have no extension.
pub trait Storage {
    fn read(&self, name: &str) -> Option<String>;
    /// False when it could not be written.
    fn write(&mut self, name: &str, text: &str) -> bool;
    /// Seconds since 1970, for "5 minutes ago"; 0 where there is no clock.
    fn now(&self) -> u64 {
        0
    }
}

/// Files that are forgotten with the game: for tests.
#[derive(Clone, Debug, Default)]
pub struct Memory {
    pub files: BTreeMap<String, String>,
    pub now: u64,
    /// nothing more fits
    pub full: bool,
}

impl Storage for Memory {
    fn read(&self, name: &str) -> Option<String> {
        self.files.get(name).cloned()
    }
    fn write(&mut self, name: &str, text: &str) -> bool {
        if !self.full {
            self.files.insert(name.into(), text.into());
        }
        !self.full
    }
    fn now(&self) -> u64 {
        self.now
    }
}

/// One place to keep a game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// 1..=SLOTS
    Slot(usize),
    Auto,
}

/// The only save there was before the slots. It shows as slot 1 until something is saved there.
pub const OLD_SAVE: &str = "autonation-3d-save";

impl Place {
    pub fn all() -> impl Iterator<Item = Place> {
        std::iter::once(Place::Auto).chain(Place::slots())
    }

    pub fn slots() -> impl Iterator<Item = Place> {
        (1..=SLOTS).map(Place::Slot)
    }

    pub fn file(self) -> String {
        match self {
            Place::Slot(n) => format!("autonation-3d-save-{n}"),
            Place::Auto => "autonation-3d-autosave".into(),
        }
    }

    pub fn title(self) -> String {
        match self {
            Place::Slot(n) => format!("Slot {n}"),
            Place::Auto => "Autosave".into(),
        }
    }

    fn text(self, storage: &dyn Storage) -> Option<String> {
        storage.read(&self.file()).or_else(|| if self == Place::Slot(1) { storage.read(OLD_SAVE) } else { None })
    }
}

/// What the list says about a save, without loading its factory.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Head {
    /// the name the player gave it
    pub name: String,
    /// tells companies with the same name apart; 0 when unknown
    pub company: u64,
    /// seconds since 1970; 0 when unknown
    pub saved_at: u64,
    pub tick: u64,
    pub round: String,
    /// a company that pays its way, not a sandbox
    pub campaign: bool,
    /// feet (x, y, z), yaw and pitch
    pub player: Option<[f32; 5]>,
    /// the hotbar, by building key
    pub hotbar: Vec<Option<String>>,
}

impl Head {
    /// What the game itself says; the name, the company and the time are the caller's.
    pub fn of(sim: &mut Sim) -> Head {
        let (tick, campaign) = (sim.state().tick, sim.state().campaign);
        Head { tick, campaign, round: current_round(sim.world()).into(), ..Head::default() }
    }

    pub fn player(&self) -> Option<Player> {
        let [x, y, z, yaw, pitch] = self.player.filter(|p| p.iter().all(|n| n.is_finite()))?;
        Some(Player::at(Vec3::new(x, y, z), yaw, pitch))
    }

    /// The hotbar's types; what this game doesn't know leaves its slot free.
    pub fn hotbar(&self) -> Vec<Option<EntityType>> {
        self.hotbar.iter().map(|k| k.as_deref().and_then(EntityType::from_key)).collect()
    }
}

/// What is in a place.
#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    Nothing,
    Game(Head),
    /// it can't be loaded, and why
    Broken(String),
}

impl Found {
    pub fn head(&self) -> Option<&Head> {
        match self {
            Found::Game(h) => Some(h),
            _ => None,
        }
    }
}

#[derive(Deserialize)]
struct File<'a> {
    format: u32,
    #[serde(default)]
    head: Head,
    #[serde(borrow)]
    game: &'a RawValue,
}

/// Only the version, which any later format will still have.
#[derive(Deserialize)]
struct Stamp {
    format: Option<u32>,
}

/// The head and the state of a save's text. Format 1 has no head.
fn open(text: &str) -> Result<(Option<Head>, &str), String> {
    let damaged = |e: serde_json::Error| format!("The file is damaged ({e}).");
    let stamp: Stamp = serde_json::from_str(text).map_err(damaged)?;
    match stamp.format {
        None => Ok((None, text)),
        Some(f) if f > FORMAT => Err(format!("A newer version of the game wrote it (save format {f}; this version reads up to {FORMAT}).")),
        Some(_) => {
            let file: File = serde_json::from_str(text).map_err(damaged)?;
            debug_assert!(file.format <= FORMAT);
            Ok((Some(file.head), file.game.get()))
        }
    }
}

fn revive(game: &str) -> Result<(Sim, usize), String> {
    Sim::deserialize_on_campus(game).map_err(|e| format!("This version can't read its factory ({e})."))
}

/// A save, ready to play.
pub struct Loaded {
    pub sim: Sim,
    pub head: Head,
    /// things that had no room on the campus and were refunded (saves from before it)
    pub homeless: usize,
}

/// Read a save from its text, whatever version of the game wrote it.
pub fn read(text: &str) -> Result<Loaded, String> {
    let (head, game) = open(text)?;
    let (mut sim, homeless) = revive(game)?;
    let head = head.unwrap_or_else(|| Head { name: "Old save".into(), ..Head::of(&mut sim) });
    Ok(Loaded { sim, head, homeless })
}

/// The text of a save.
pub fn write(head: &Head, sim: &Sim) -> String {
    let head = serde_json::to_string(head).expect("plain data");
    format!("{{\"format\":{FORMAT},\"head\":{head},\"game\":{}}}", sim.serialize())
}

/// Load what is in a place. None when it is empty.
pub fn load(storage: &dyn Storage, place: Place) -> Option<Result<Loaded, String>> {
    place.text(storage).map(|t| read(&t))
}

/// What is in a place, for the list.
pub fn look(storage: &dyn Storage, place: Place) -> Found {
    let Some(text) = place.text(storage) else { return Found::Nothing };
    match open(&text) {
        Ok((Some(head), _)) => Found::Game(head),
        Ok((None, _)) => match read(&text) {
            Ok(l) => Found::Game(l.head),
            Err(e) => Found::Broken(e),
        },
        Err(e) => Found::Broken(e),
    }
}

/// Every place and what is in it, the autosave first.
pub fn list(storage: &dyn Storage) -> Vec<(Place, Found)> {
    Place::all().map(|p| (p, look(storage, p))).collect()
}

/// The save to go on with: the latest one, or the one played longest where the time is unknown.
pub fn latest(files: &[(Place, Found)]) -> Option<(Place, &Head)> {
    files.iter().filter_map(|(p, f)| f.head().map(|h| (*p, h))).max_by_key(|(_, h)| (h.saved_at, h.tick))
}

/// An autosave whose company would be lost by starting another: no slot has it at least as far along.
pub fn only_in_autosave(files: &[(Place, Found)]) -> Option<&Head> {
    let auto = files.iter().find(|(p, _)| *p == Place::Auto)?.1.head()?;
    let kept = files.iter().filter(|(p, _)| *p != Place::Auto).filter_map(|(_, f)| f.head()).any(|h| h.company == auto.company && h.tick >= auto.tick);
    (!kept).then_some(auto)
}

/// "just now", "5 minutes ago", "3 days ago"; empty when unknown.
pub fn ago(then: u64, now: u64) -> String {
    if then == 0 || now == 0 {
        return String::new();
    }
    let s = now.saturating_sub(then);
    let (n, unit) = match s {
        0..60 => return "just now".into(),
        60..3600 => (s / 60, "minute"),
        3600..86400 => (s / 3600, "hour"),
        _ => (s / 86400, "day"),
    };
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

/// Names for a new company, until the player finds a worse one.
const NAMES: [&str; 12] = [
    "Hallucorp",
    "Runway Zero",
    "Ship Happens",
    "Stealth Mode Inc",
    "Post-Revenue Labs",
    "Promptwell",
    "Agentic Bakery",
    "Vibe Systems",
    "Disruptly",
    "Series Sea",
    "Pivot & Sons",
    "Works on My Machine",
];

pub fn name_for(seed: u32) -> &'static str {
    NAMES[(seed.wrapping_mul(2654435761) >> 16) as usize % NAMES.len()]
}
