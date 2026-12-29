//! Autonation's game simulation: every rule and every number the player sees. Pure Rust, no
//! renderer, deterministic (fixed 20 ticks/s, seeded RNG, no clock). The client only draws
//! what it reports and queues actions.

pub mod actions;
pub mod areas;
pub mod blueprint;
pub mod cash;
pub mod clients;
pub mod company;
pub mod config;
pub mod copies;
pub mod entities;
pub mod glossary;
pub mod goals;
pub mod grid;
pub mod humans;
pub mod inspect;
pub mod jobs;
pub mod layout;
pub mod links;
pub mod moves;
pub mod objectives;
pub mod playthrough;
pub mod ports;
pub mod rates;
pub mod recipes;
pub mod research;
pub mod rng;
pub mod samples;
pub mod scenarios;
pub mod sim;
pub mod sprints;
pub mod stock;
pub mod staff;
pub mod stages;
pub mod test_map;
pub mod tutorial;
pub mod types;
pub mod undo;
pub mod upgrades;
pub mod world;

pub use sim::{CreateOptions, Sim, create_state};
pub use types::*;
pub use world::{EventLevel, NetworkInfo, SimEvent};
