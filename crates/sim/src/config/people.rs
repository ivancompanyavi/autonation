//! The people the company hires (Design doc, "People are hired"): what Hire & Sons offers, and the posts that
//! buildings have for them.

use serde::{Deserialize, Serialize};

/// How good somebody is at their job, whatever the job. It changes how fast they work and nothing else.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    Junior,
    Intermediate,
    Senior,
    Staff,
}

impl Level {
    pub const ALL: [Level; 4] = [Level::Junior, Level::Intermediate, Level::Senior, Level::Staff];

    pub fn def(self) -> &'static LevelDef {
        &LEVELS[self as usize]
    }

    pub fn key(self) -> &'static str {
        match self {
            Level::Junior => "junior",
            Level::Intermediate => "intermediate",
            Level::Senior => "senior",
            Level::Staff => "staff",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
pub struct LevelDef {
    pub name: &'static str,
    /// how fast a building works with them in it; the people of one building add up
    pub speed: f64,
    /// $ to the agency, once. Nobody gets a salary
    pub price: f64,
}

/// What the agency offers, in the order of `Level`. Which sprint opens each is in SPRINTS.
pub const LEVELS: [LevelDef; 4] = [
    LevelDef { name: "Junior", speed: 0.5, price: 1_000.0 },
    LevelDef { name: "Intermediate", speed: 1.0, price: 6_000.0 },
    LevelDef { name: "Senior", speed: 1.5, price: 25_000.0 },
    LevelDef { name: "Staff engineer", speed: 2.0, price: 80_000.0 },
];

/// The posts for people in a building.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
pub struct PostsDef {
    pub count: usize,
    /// who will do: this level or better
    pub from: Level,
    /// an agent does the work here, and somebody may sign it off. Without `optional`, nothing happens until
    /// there is somebody in
    pub optional: bool,
}

/// First names of the people, dealt out as they are hired.
pub const HUMAN_NAMES: &[&str] = &[
    "Dana", "Luis", "Priya", "Tom", "Aiko", "Marta", "Kofi", "Elena", "Sam", "Noor", "Iván", "Grace", "Omar", "Lena", "Raj", "Chloe",
    "Bruno", "Yara", "Finn", "Ingrid", "Mateo", "Zoe", "Hugo", "Amina", "Theo", "Saori", "Pablo", "Nadia", "Oscar", "Leila", "Jonas", "Ruth", "Emeka",
];
