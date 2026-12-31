//! The 3D client's logic, with no engine: the player and camera, the build tool, what to draw
//! and the HUD's text. `crates/game3d` is a thin Bevy adapter over it: it reads input into an
//! `Input`, calls `Game::frame` and draws `scene` and `hud`. Keeping this free of Bevy lets it be
//! tested headless and survive Bevy's API changes (Ivan, 2026-12-21).
//!
//! It holds no game rule: every rule and number comes from `autonation-sim`.

pub mod build_menu;
pub mod campus_guide;
pub mod capture;
pub mod cast;
pub mod cinema;
pub mod clients;
pub mod crowd;
pub mod faces;
pub mod frames;
pub mod errands;
pub mod game;
pub mod gear;
pub mod glossary;
pub mod guidance;
pub mod hud;
pub mod icons;
pub mod keys;
pub mod loading;
pub mod machine_panel;
pub mod menu;
pub mod models;
pub mod motion;
pub mod people;
pub mod place;
pub mod player;
pub mod room;
pub mod run;
pub mod saves;
pub mod scene;
pub mod settings;
pub mod shop;
pub mod soak;
pub mod sound;
pub mod library;
pub mod lobby;
pub mod row;
pub mod surroundings;
pub mod talk;
pub mod touch;
pub mod version;
pub mod workplaces;

pub use game::{Command, Game, Input, Panel, Start, View};
pub use saves::Storage;
pub use version::version;
