//! Plays what `autonation_client::sound` reports: each cue once, and one voice per looping sound that
//! fades in and out and follows its place. What sounds, where and how loud is decided there, distance
//! included: here the engine only says from which side it comes.

use std::collections::HashMap;

use autonation_client::sound::{self, Mix, Source};
use bevy::audio::{AudioSinkPlayback, Volume};
use bevy::prelude::*;

use crate::input::FrameSet;
use crate::{GameRes, ParamsRes};

pub struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Sounds>()
            .add_systems(Startup, spawn_ears)
            .add_systems(Update, (move_ears, play_cues, play_loops, place_voices, play_beds, drop_old_cues).chain().after(FrameSet).run_if(not_recording).run_if(crate::loading::over));
    }
}

/// Screenshots are silent.
fn not_recording(params: Res<ParamsRes>) -> bool {
    !params.0.recording()
}

/// Every sound file, loaded once.
#[derive(Resource)]
struct Sounds(HashMap<&'static str, Handle<AudioSource>>);

impl FromWorld for Sounds {
    fn from_world(world: &mut World) -> Self {
        let server = world.resource::<AssetServer>();
        Sounds(sound::files().into_iter().map(|f| (f, server.load(f))).collect())
    }
}

impl Sounds {
    fn player(&self, file: &str) -> AudioPlayer {
        AudioPlayer::new(self.0[file].clone())
    }
}

#[derive(Component)]
struct Ears;

/// A cue, and the seconds since it started.
#[derive(Component)]
struct CueVoice(f32);

/// A cue is over by now. Without a sound device, or before a browser allows sound, it never plays
/// and would otherwise wait forever.
const CUE_SECONDS: f32 = 6.0;

/// A sound that goes on: what it belongs to and how loud it is now.
#[derive(Component)]
struct LoopVoice {
    source: Source,
    file: &'static str,
    gain: f32,
}

#[derive(Component)]
struct BedVoice(usize);

/// How fast a loop and a background reach their new loudness, per second.
const LOOP_FADE: f32 = 4.0;
const BED_FADE: f32 = 1.5;

/// Metres between the ears.
const HEAD: f32 = 0.2;

fn spawn_ears(mut commands: Commands) {
    // Rodio makes the ear that is farther from a sound the louder one, which only a head metres wide
    // makes up for. With the ears swapped, sounds come from the side they are on.
    let ears = SpatialListener { left_ear_offset: Vec3::X * HEAD / 2.0, right_ear_offset: Vec3::NEG_X * HEAD / 2.0 };
    commands.spawn((Ears, ears, Transform::default()));
}

/// This frame's mix, for the systems below.
fn move_ears(mut commands: Commands, mut game: ResMut<GameRes>, mut ears: Single<&mut Transform, With<Ears>>) {
    let mix = sound::mix(&mut game.0);
    ears.translation = mix.ears;
    ears.rotation = Quat::from_rotation_y(mix.yaw);
    commands.insert_resource(MixRes(mix));
}

#[derive(Resource)]
struct MixRes(Mix);

/// Where in the world a voice is heard from.
#[derive(Component)]
struct HeardFrom(Vec3);

/// The engine makes nothing softer that is closer than a metre. Every voice is held this near the ears, on
/// the side it comes from, so all the distance there is to hear is the one in its gain.
const REACH: f32 = 0.5;

/// Rodio adds up the two (equal) channels of a file it places somewhere, without halving them.
const BOTH_CHANNELS: f32 = 0.5;

fn beside(ears: Vec3, from: Vec3) -> Vec3 {
    ears + (from - ears).clamp_length_max(REACH)
}

fn place_voices(mix: Res<MixRes>, mut voices: Query<(&HeardFrom, &mut Transform), Without<Ears>>) {
    for (from, mut place) in &mut voices {
        place.set_if_neq(Transform::from_translation(beside(mix.0.ears, from.0)));
    }
}

fn play_cues(mut commands: Commands, game: Res<GameRes>, mix: Res<MixRes>, sounds: Res<Sounds>) {
    if mix.0.master <= 0.0 {
        return;
    }
    for c in &game.0.sound.cues {
        let mut how = PlaybackSettings::DESPAWN.with_spatial(c.at.is_some());
        let channels = if c.at.is_some() { BOTH_CHANNELS } else { 1.0 };
        how.volume = Volume::Linear(c.gain * mix.0.effects * mix.0.master * channels);
        how.speed = c.speed;
        let from = c.at.unwrap_or(mix.0.ears);
        commands.spawn((CueVoice(0.0), sounds.player(c.file), how, HeardFrom(from), Transform::from_translation(beside(mix.0.ears, from))));
    }
}

fn drop_old_cues(mut commands: Commands, time: Res<Time>, mut cues: Query<(Entity, &mut CueVoice)>) {
    for (e, mut age) in &mut cues {
        age.0 += time.delta_secs();
        if age.0 > CUE_SECONDS {
            commands.entity(e).despawn();
        }
    }
}

/// `now` a step closer to `want`.
fn fade(now: f32, want: f32, step: f32) -> f32 {
    now + (want - now).clamp(-step, step)
}

fn play_loops(
    mut commands: Commands,
    time: Res<Time>,
    mix: Res<MixRes>,
    sounds: Res<Sounds>,
    mut voices: Query<(Entity, &mut LoopVoice, &mut HeardFrom, Option<&mut SpatialAudioSink>)>,
) {
    let mix = &mix.0;
    let step = time.delta_secs() * LOOP_FADE;
    let mut waiting: HashMap<Source, _> = if mix.master > 0.0 { mix.loops.iter().map(|l| (l.source, l)).collect() } else { HashMap::new() };
    for (e, mut voice, mut from, sink) in &mut voices {
        // a machine that changes its sound fades out and starts again with the other one
        let same = waiting.get(&voice.source).is_some_and(|l| l.file == voice.file);
        let goes_on = if same { waiting.remove(&voice.source) } else { None };
        voice.gain = fade(voice.gain, goes_on.map_or(0.0, |l| l.gain), step);
        if goes_on.is_none() && voice.gain <= 0.0 {
            commands.entity(e).despawn();
            continue;
        }
        if let Some(l) = goes_on {
            from.0 = l.pos;
        }
        if let Some(mut sink) = sink {
            sink.set_volume(Volume::Linear(voice.gain * mix.master * BOTH_CHANNELS));
            if let Some(l) = goes_on {
                sink.set_speed(l.speed);
            }
        }
    }
    for l in waiting.into_values() {
        commands.spawn((
            LoopVoice { source: l.source, file: l.file, gain: 0.0 },
            sounds.player(l.file),
            PlaybackSettings::LOOP.with_spatial(true).with_volume(Volume::Linear(0.0)).with_speed(l.speed),
            HeardFrom(l.pos),
            Transform::from_translation(beside(mix.ears, l.pos)),
        ));
    }
}

fn play_beds(mut commands: Commands, time: Res<Time>, mix: Res<MixRes>, sounds: Res<Sounds>, mut voices: Query<(&BedVoice, &mut AudioSink)>, mut started: Local<bool>) {
    let mix = &mix.0;
    if !*started {
        *started = true;
        for (i, bed) in mix.beds.iter().enumerate() {
            commands.spawn((BedVoice(i), sounds.player(bed.file), PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0))));
        }
    }
    for (bed, mut sink) in &mut voices {
        let want = mix.beds[bed.0].gain * mix.master;
        let now = sink.volume().to_linear();
        sink.set_volume(Volume::Linear(fade(now, want, time.delta_secs() * BED_FADE)));
    }
}
