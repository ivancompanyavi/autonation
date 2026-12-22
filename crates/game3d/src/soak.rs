//! The soak test: `--soak=<seconds>` lets `autonation_client::soak` play the game that `--scenario=` names, for
//! that long by the clock once everything has loaded, and then quits. `--seed=<n>` plays it differently.
//! It ends with a line that says what happened, and with an error if something went wrong: anything logged
//! as an error, or memory or things in the world that keep growing. A panic ends it by itself.
//! `tools/soak.sh` plays every scenario.

use std::time::{Duration, Instant};

use autonation_client::settings::Quality;
use autonation_client::soak::Soak;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;

use crate::gauge::blind::{self, Blind};
use crate::loading::Loading;
use crate::{GameRes, crash};

pub struct SoakPlugin;

impl Plugin for SoakPlugin {
    fn build(&self, app: &mut App) {
        let Some(seconds) = crate::lookup("soak").and_then(|n| n.parse().ok()) else { return };
        let seed = crate::lookup("seed").and_then(|n| n.parse().ok()).unwrap_or(1);
        app.insert_resource(Soaking { player: Soak::new(seed), seconds, since: None, frames: 0, at_first: None, quality: (Quality::High, 0), memory: Vec::new() })
            // however long a frame takes to draw here, the game goes on as at 10 frames a second
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(100)))
            .add_systems(Last, watch);
        blind::add(app);
    }
}

#[derive(Resource)]
pub struct Soaking {
    pub player: Soak,
    seconds: u64,
    since: Option<Instant>,
    frames: u32,
    /// how much there was once the game had settled
    at_first: Option<Size>,
    /// the quality it is drawn in, and since which frame
    quality: (Quality, u32),
    /// Megabytes in every frame, by quality: what another quality takes is not a leak.
    memory: Vec<(Quality, Vec<usize>)>,
}

/// What must not grow for ever.
#[derive(Clone, Copy)]
struct Size {
    /// megabytes; 0 where the system doesn't say
    memory: usize,
    /// everything the engine keeps
    entities: usize,
    /// what stands in the factory
    pieces: usize,
}

/// One frame in so many is drawn; the others are only prepared, or a machine without a graphics card would
/// hardly get anywhere.
fn drawn() -> u32 {
    crate::lookup("drawn").and_then(|n| n.parse().ok()).unwrap_or(40)
}

/// Growth that isn't a leak: what the player builds takes room too.
const MORE_MEMORY: usize = 450;
const MORE_ENTITIES: usize = 60;

fn memory() -> usize {
    let pages = std::fs::read_to_string("/proc/self/statm").ok().and_then(|s| s.split(' ').nth(1)?.parse::<usize>().ok());
    pages.unwrap_or(0) * 4096 / 1_000_000
}

#[allow(clippy::too_many_arguments)]
fn watch(mut soak: ResMut<Soaking>, game: Res<GameRes>, blind: Res<Blind>, loading: Option<Res<Loading>>, all: Query<()>, mut exit: MessageWriter<AppExit>) {
    if soak.since.is_none() {
        if loading.is_some() {
            return;
        }
        soak.since = Some(Instant::now());
    }
    soak.frames += 1;
    blind.set(soak.frames % drawn() != 0);
    let ran = soak.since.map_or(0, |s| s.elapsed().as_secs());
    let state = game.0.sim.state();
    let now = Size { memory: memory(), entities: all.iter().count(), pieces: state.entities.len() };
    if soak.frames.is_multiple_of(200) {
        info!("soak: frame {}, {} pieces, {} entities, {} MB, {:?}", soak.frames, now.pieces, now.entities, now.memory, soak.quality.0);
    }
    let quality = game.0.settings.quality;
    if quality != soak.quality.0 {
        info!("soak: from {:?} to {quality:?} at {} MB", soak.quality.0, now.memory);
        soak.quality = (quality, soak.frames);
    }
    // settled: a few frames were drawn in it
    if ran >= soak.seconds / 4 && soak.frames >= soak.quality.1 + 4 * drawn() {
        match soak.memory.iter_mut().find(|(q, _)| *q == quality) {
            Some((_, all)) => all.push(now.memory),
            None => soak.memory.push((quality, vec![now.memory])),
        }
    }
    if ran >= soak.seconds / 4 && soak.at_first.is_none() {
        soak.at_first = Some(now);
    }
    if ran < soak.seconds {
        return;
    }
    let first = soak.at_first.unwrap_or(now);
    let built = now.pieces.saturating_sub(first.pieces);
    let mut wrong = Vec::new();
    if crash::errors() > 0 {
        wrong.push(format!("{} errors in the log", crash::errors()));
    }
    // A software renderer keeps its pictures in here too, and an old one of hundreds of MB stays for a few frames
    // beside the new one. So compare the least that the first half needed with the least that the second did.
    let least = |all: &[usize]| all.iter().copied().min().unwrap_or(0);
    for (quality, all) in &soak.memory {
        let (first, last) = all.split_at(all.len() / 2);
        let (first, last) = (least(first), least(last));
        if all.len() > 1 && last > first + MORE_MEMORY {
            wrong.push(format!("memory keeps growing ({quality:?}: {first} to {last} MB)"));
        }
    }
    if now.entities > first.entities * 2 + MORE_ENTITIES * built {
        wrong.push("things in the world keep growing".into());
    }
    println!(
        "soaked seconds={ran} frames={} deeds={} game_seconds={} pieces={}..{} entities={}..{} memory_mb={}..{} {}",
        soak.frames,
        soak.player.deeds,
        state.tick / 20,
        first.pieces,
        now.pieces,
        first.entities,
        now.entities,
        first.memory,
        now.memory,
        if wrong.is_empty() { "ok".into() } else { format!("FAILED: {}", wrong.join(", ")) }
    );
    exit.write(if wrong.is_empty() { AppExit::Success } else { AppExit::error() });
}
