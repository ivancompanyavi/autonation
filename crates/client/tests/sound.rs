//! What is heard, headless: cues for what happened, loops for the machines at work, volume and mute.

use autonation_client::menu::Act;
use autonation_client::saves::{self, Head, Memory, Place};
use autonation_client::settings::FILE;
use autonation_client::models::CELL;
use autonation_client::sound::{Bed, Cue, FAR, Hum, MAX_VOLUME, NEAR, Settings, Source, VOICES, files, heard, mix};
use autonation_client::{Command, Game, Input, Start};
use autonation_sim::config::{SPRINTS, milestone};
use autonation_sim::{Action, ActionKind, Entity, EntityType, ItemKind, LineType, MachineType};
use glam::{Vec2, Vec3};

/// One frame of a tick's length; the cues it sounded.
fn frame(g: &mut Game, input: Input) -> Vec<Cue> {
    g.frame(&Input { dt: 0.05, pointer_locked: true, ..input }, &mut Memory::default());
    g.sound.cues.iter().map(|c| c.cue).collect()
}

fn command(g: &mut Game, c: Command) -> Vec<Cue> {
    let mut heard = frame(g, Input { commands: vec![c], ..Input::default() });
    heard.extend(idle(g, 2));
    heard
}

fn idle(g: &mut Game, frames: usize) -> Vec<Cue> {
    (0..frames).flat_map(|_| frame(g, Input::default())).collect()
}

fn click(g: &mut Game) -> Vec<Cue> {
    let mut heard = frame(g, Input { primary_pressed: true, primary_held: true, ..Input::default() });
    heard.extend(idle(g, 2));
    heard
}

/// Standing on an empty floor in a sandbox, looking at the cell about one ahead.
fn sandbox() -> Game {
    let mut g = Game::new(Start::Sandbox(3));
    stand(&mut g, 12.5, 10.5);
    idle(&mut g, 10);
    g
}

fn stand(g: &mut Game, x: f32, y: f32) {
    g.player.feet = Vec3::new(x * CELL, 0.0, y * CELL);
    g.player.yaw = 0.0;
    g.player.pitch = -0.35;
}

#[test]
fn every_sound_has_its_file_and_no_file_is_left_over() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../game3d/assets");
    let mut there: Vec<String> =
        std::fs::read_dir(dir.join("sounds")).unwrap().map(|e| format!("sounds/{}", e.unwrap().file_name().to_string_lossy())).collect();
    there.sort();
    assert_eq!(files(), there);
    // with one channel the engine flips left and right at random (see `sounds/build.py`)
    for file in files() {
        let bytes = std::fs::read(dir.join(file)).unwrap();
        let header = bytes.windows(7).position(|w| w == b"\x01vorbis").unwrap();
        assert_eq!(bytes[header + 11], 2, "{file} has two channels");
    }
}

#[test]
fn each_kind_of_piece_sounds_its_own_when_it_lands() {
    for (ty, cue) in [
        (EntityType::Machine(MachineType::Office), Cue::PlaceBuilding),
        (EntityType::Belt, Cue::PlaceBelt),
        (EntityType::Line(LineType::PowerLine), Cue::PlaceCable),
    ] {
        let mut g = sandbox();
        assert_eq!(command(&mut g, Command::Hold(ty)), [Cue::Pick]);
        if ty.machine().is_none() {
            assert_eq!(click(&mut g), [Cue::Pick], "the start of a run");
        }
        assert_eq!(click(&mut g), [cue], "{ty:?}");
    }
}

#[test]
fn a_cue_comes_from_where_it_happened() {
    let mut g = sandbox();
    command(&mut g, Command::Hold(EntityType::Belt));
    click(&mut g);
    let (x, y) = g.target.anchor.unwrap();
    frame(&mut g, Input { primary_pressed: true, primary_held: true, ..Input::default() });
    let at = g.sound.cues[0].at.unwrap();
    assert_eq!(at, Vec3::new((x as f32 + 0.5) * CELL, 0.0, (y as f32 + 0.5) * CELL));
}

#[test]
fn a_blocked_spot_refuses_and_places_nothing() {
    let mut g = sandbox();
    command(&mut g, Command::Hold(EntityType::Machine(MachineType::Office)));
    click(&mut g);
    assert!(g.target.blocked.is_some());
    assert_eq!(click(&mut g), [Cue::Invalid]);
}

#[test]
fn an_action_the_sim_refuses_sounds_refused() {
    let mut g = Game::new(Start::Tutorial(1));
    idle(&mut g, 10);
    assert_eq!(command(&mut g, Command::Pitch), [Cue::Invalid]);
}

#[test]
fn rotating_dismantling_and_undoing_are_heard() {
    let mut g = sandbox();
    command(&mut g, Command::Hold(EntityType::Machine(MachineType::Office)));
    assert_eq!(command(&mut g, Command::Rotate), [Cue::Rotate], "in hand");
    click(&mut g);
    command(&mut g, Command::Slot(0));
    assert_eq!(command(&mut g, Command::Rotate), [Cue::Rotate], "built");
    assert_eq!(command(&mut g, Command::ToggleDismantle), [Cue::Pick]);
    assert_eq!(click(&mut g), [Cue::Dismantle]);
    assert_eq!(command(&mut g, Command::Undo), [Cue::PlaceBuilding], "undo puts it back");
}

#[test]
fn building_while_paused_is_heard_too() {
    let mut g = sandbox();
    g.speed = 0;
    command(&mut g, Command::Hold(EntityType::Belt));
    click(&mut g);
    assert_eq!(click(&mut g), [Cue::PlaceBelt]);
}

#[test]
fn windows_open_and_close() {
    let mut g = sandbox();
    assert_eq!(command(&mut g, Command::ToggleBuildMenu), [Cue::MenuOpen]);
    assert_eq!(command(&mut g, Command::Hold(EntityType::Belt)), [Cue::MenuClose], "taking a piece closes the menu, once");
    assert_eq!(command(&mut g, Command::ToggleResearch), [Cue::MenuOpen]);
    assert_eq!(command(&mut g, Command::Close), [Cue::MenuClose]);
}

#[test]
fn shipping_and_closing_a_pitch_are_celebrated() {
    let mut g = Game::new(Start::SeriesA);
    let mut ships = 0;
    let before = g.sim.state().stats.shipped;
    for _ in 0..2400 {
        ships += frame(&mut g, Input::default()).iter().filter(|c| **c == Cue::Ship).count() as u64;
    }
    let shipped = g.sim.state().stats.shipped - before;
    assert!(shipped > 0 && ships > 0 && ships <= shipped, "{ships} cues for {shipped} features");

    let mut g = Game::new(Start::Tutorial(1));
    g.sim.state_mut().company.cash = 1e9;
    g.sim.state_mut().stats.products.insert("feature".into(), milestone(1).unwrap().requires_product.unwrap().count);
    g.sim.state_mut().sprints.done = SPRINTS.iter().filter(|s| s.round == 0).map(|s| s.id.to_string()).collect();
    let heard = command(&mut g, Command::Pitch);
    assert!(heard.contains(&Cue::PitchClosed), "{heard:?}");
}

#[test]
fn a_burst_of_the_same_cue_does_not_pile_up() {
    let mut g = sandbox();
    for x in 0..8 {
        g.sim.queue(Action::new(ActionKind::Place { ty: EntityType::Belt, x, y: 2, dir: Some(1), model: None, tier: None }));
    }
    assert_eq!(idle(&mut g, 1), [Cue::PlaceBelt]);
}

/// Spoil the next code block that reaches the assembler, and run until it jams on it.
fn jam(g: &mut Game, fake_green: bool) -> Vec<Cue> {
    let (x, y) = {
        let m = g.sim.state().entities.values().filter_map(|e| e.as_machine()).find(|m| m.ty == MachineType::ProductStudio).unwrap();
        (m.x, m.y)
    };
    let mut heard = Vec::new();
    for _ in 0..4000 {
        for e in g.sim.state_mut().entities.values_mut() {
            if let Entity::Belt(b) = e
                && (x - 1..=x + 3).contains(&b.x)
                && (y - 1..=y + 3).contains(&b.y)
                && let Some(item) = b.item.as_mut().filter(|i| i.kind == ItemKind::Code)
            {
                item.defective = true;
                item.fake_green = fake_green;
            }
        }
        heard.extend(frame(g, Input::default()));
        if g.sim.state().entities.values().filter_map(|e| e.as_machine()).any(|m| m.jammed) {
            return heard;
        }
    }
    panic!("the assembler never jammed");
}

#[test]
fn a_fake_green_jam_has_its_own_alarm() {
    for (fake, cue, other) in [(true, Cue::FakeGreen, Cue::Jam), (false, Cue::Jam, Cue::FakeGreen)] {
        let mut g = Game::new(Start::SeriesA);
        idle(&mut g, 1);
        let heard = jam(&mut g, fake);
        assert!(heard.contains(&cue) && !heard.contains(&other), "{heard:?}");
        assert!(!idle(&mut g, 100).contains(&cue), "one alarm per jam");
        let (x, y) = g.sim.state().entities.values().filter_map(|e| e.as_machine()).find(|m| m.jammed).map(|m| (m.x, m.y)).unwrap();
        g.sim.queue(Action::new(ActionKind::ClearJam { x, y }));
        assert!(idle(&mut g, 1).contains(&Cue::ClearJam));
    }
}

#[test]
fn a_loaded_game_does_not_ring_its_old_jams() {
    let mut g = Game::new(Start::SeriesA);
    jam(&mut g, true);
    let text = saves::write(&Head::default(), &g.sim);
    let mut g = Game::new(Start::Sandbox(1));
    let mut disk = Memory::default();
    disk.files.insert(Place::Slot(1).file(), text);
    g.settings.sound.volume = 3;
    g.frame(&Input { dt: 0.05, commands: vec![Command::Load, Command::Menu(Act::Load(Place::Slot(1)))], ..Input::default() }, &mut disk);
    assert!(g.sound.cues.iter().all(|c| !matches!(c.cue, Cue::Jam | Cue::FakeGreen | Cue::Ship)));
    assert_eq!(g.settings.sound.volume, 3, "loading keeps the volume");
}

fn walk(g: &mut Game, sprint: bool, frames: usize) -> Vec<Cue> {
    (0..frames).flat_map(|_| frame(g, Input { wish: Vec2::new(0.0, 1.0), sprint, ..Input::default() })).collect()
}

#[test]
fn feet_are_heard_only_when_they_move() {
    let mut g = sandbox();
    assert!(idle(&mut g, 40).is_empty());
    // two seconds each: 12 m walking, 24 m running
    let walked = walk(&mut g, false, 40);
    assert!((4..=6).contains(&walked.len()) && walked.iter().all(|c| *c == Cue::Footstep), "{walked:?}");
    stand(&mut g, 12.5, 14.5);
    let ran = walk(&mut g, true, 40).len();
    assert!(ran > walked.len(), "running steps faster: {ran}");
    // against the north wall there is no walking
    walk(&mut g, true, 120);
    walk(&mut g, false, 10);
    assert!(walk(&mut g, false, 40).is_empty());
    // the yard sounds different
    stand(&mut g, 40.5, 30.5);
    assert!(walk(&mut g, false, 20).contains(&Cue::FootstepOutside));
}

#[test]
fn a_jump_leaves_the_floor_and_lands_once() {
    let mut g = sandbox();
    let mut heard = frame(&mut g, Input { jump: true, ..Input::default() });
    heard.extend(idle(&mut g, 40));
    assert_eq!(heard, [Cue::Jump, Cue::Land]);
}

#[test]
fn machines_at_work_hum_near_the_player_and_fall_silent_when_paused() {
    let mut g = Game::new(Start::SeriesA);
    stand(&mut g, 38.0, 11.0);
    idle(&mut g, 1200);
    let m = mix(&mut g);
    let machines: Vec<_> = m.loops.iter().filter(|l| matches!(l.source, Source::Machine(_))).collect();
    assert!(machines.len() > 3 && machines.len() <= VOICES, "{}", machines.len());
    assert!(machines.iter().any(|l| l.state == Hum::Working));
    assert_eq!(m.loops.iter().filter(|l| l.source == Source::Belts).count(), 1, "one voice for all belts");
    assert!(m.loops.iter().all(|l| l.gain > 0.0 && l.gain <= 1.0 && (0.6..1.5).contains(&l.speed)));
    // far away nothing is left of them
    stand(&mut g, 90.0, 60.0);
    frame(&mut g, Input::default());
    assert!(mix(&mut g).loops.is_empty());
    stand(&mut g, 12.0, 9.0);
    g.speed = 0;
    let still = mix(&mut g);
    assert!(still.loops.is_empty() && still.beds[0].gain > 0.0, "the room goes on");
}

#[test]
fn a_machine_that_needs_the_player_sounds_faulty() {
    let mut g = sandbox();
    // a server with no power
    g.sim.queue(Action::new(ActionKind::Place { ty: EntityType::Machine(MachineType::Server), x: 11, y: 6, dir: Some(1), model: None, tier: None }));
    idle(&mut g, 2);
    assert!(mix(&mut g).loops.is_empty(), "nothing at work yet");
    idle(&mut g, 1200);
    let loops = mix(&mut g).loops;
    assert_eq!(loops.iter().map(|l| l.state).collect::<Vec<_>>(), [Hum::Fault]);
}

#[test]
fn the_room_and_the_yard_have_their_own_air() {
    let mut g = sandbox();
    let inside = mix(&mut g).beds;
    stand(&mut g, 40.5, 30.5);
    let outside = mix(&mut g).beds;
    stand(&mut g, 40.5, 10.5);
    let hall = mix(&mut g).beds;
    let loudest = |beds: &[Bed]| beds.iter().max_by(|a, b| a.gain.total_cmp(&b.gain)).unwrap().file;
    assert_eq!([loudest(&inside), loudest(&outside), loudest(&hall)], ["sounds/room.ogg", "sounds/yard.ogg", "sounds/office_air.ogg"]);
}

#[test]
fn distance_softens() {
    assert_eq!(heard(0.0), 1.0);
    assert_eq!(heard(NEAR), 1.0);
    for d in 3..FAR as i32 {
        assert!(heard(d as f32 + 1.0) < heard(d as f32), "{d} m");
    }
    assert_eq!(heard(FAR), 0.0);
}

/// A machine alone in the hall, with the player `away` metres from its south side.
fn beside_a_machine(away: f32) -> Game {
    let mut g = sandbox();
    // a server with no power complains until somebody comes
    g.sim.queue(Action::new(ActionKind::Place { ty: EntityType::Machine(MachineType::Server), x: 11, y: 2, dir: Some(1), model: None, tier: None }));
    idle(&mut g, 1200);
    let size = autonation_sim::entities::size_of(EntityType::Machine(MachineType::Server));
    g.player.feet = Vec3::new(12.0 * CELL, 0.0, (2 + size) as f32 * CELL + away);
    g
}

#[test]
fn a_machine_is_much_louder_beside_it_than_across_the_hall() {
    let gain = |away| {
        let m = mix(&mut beside_a_machine(away));
        assert_eq!(m.loops.len(), 1, "at {away} m");
        // it is heard from the side the player is at, not from its middle
        assert!((m.loops[0].pos.distance(m.ears) - away).abs() < 0.2, "at {away} m");
        m.loops[0].gain
    };
    let (beside, close, across) = (gain(1.0), gain(6.0), gain(12.0));
    assert!(beside > 3.0 * close, "{beside} {close}");
    assert!(beside > 10.0 * across, "{beside} {across}");
}

#[test]
fn a_dock_rings_where_it_stands() {
    let ring = |dx: f32| {
        let mut g = Game::new(Start::SeriesA);
        let (x, y) = {
            let m = g.sim.state().entities.values().filter_map(|e| e.as_machine()).find(|m| m.ty == MachineType::ShipIt).unwrap();
            (m.x, m.y)
        };
        stand(&mut g, x as f32 + dx, y as f32 + 0.5);
        for _ in 0..2400 {
            frame(&mut g, Input::default());
            if let Some(c) = g.sound.cues.iter().find(|c| c.cue == Cue::Ship) {
                assert!(c.at.is_some());
                return c.gain;
            }
        }
        panic!("nothing shipped");
    };
    let (beside, far) = (ring(-0.5), ring(-12.0));
    assert!(beside > 8.0 * far && far > 0.0, "{beside} {far}");
}

#[test]
fn an_alarm_is_softer_from_afar_but_never_lost() {
    let alarm = |away: f32| {
        let mut g = Game::new(Start::SeriesA);
        idle(&mut g, 1);
        let (x, y) = {
            let m = g.sim.state().entities.values().filter_map(|e| e.as_machine()).find(|m| m.ty == MachineType::ProductStudio).unwrap();
            (m.x, m.y)
        };
        stand(&mut g, x as f32 + away, y as f32 - 0.25);
        jam(&mut g, true);
        let c = g.sound.cues.iter().find(|c| c.cue == Cue::FakeGreen).expect("the alarm rings the moment it jams");
        assert!(c.at.is_some());
        c.gain
    };
    let (beside, far) = (alarm(0.5), alarm(-25.0));
    assert!(beside > 3.0 * far, "{beside} {far}");
    assert!(far > 0.05, "{far}");
}

#[test]
fn volume_and_mute_are_remembered() {
    let mut disk = Memory::default();
    let mut g = Game::new(Start::Sandbox(1));
    g.load_settings(&disk);
    assert_eq!(g.settings.sound, Settings::default());
    let mut press = |c: Command| g.frame(&Input { dt: 0.05, commands: vec![c], ..Input::default() }, &mut disk);
    press(Command::Softer);
    press(Command::ToggleMute);
    assert_eq!(mix(&mut g).master, 0.0);
    assert_eq!(g.notice.as_ref().unwrap().0, "Sound off");

    let mut again = Game::new(Start::Sandbox(1));
    again.load_settings(&disk);
    assert_eq!(again.settings.sound, Settings { volume: Settings::default().volume - 1, muted: true, ..Settings::default() });
    // turning it up brings the sound back, and stops at the top
    for _ in 0..20 {
        again.frame(&Input { dt: 0.05, commands: vec![Command::Louder], ..Input::default() }, &mut disk);
    }
    assert_eq!(again.settings.sound, Settings { volume: MAX_VOLUME, muted: false, ..Settings::default() });
    assert_eq!(mix(&mut again).master, 1.0);

    // a broken file is no reason to be silent
    disk.files.insert(FILE.into(), "{".into());
    again.load_settings(&disk);
    assert_eq!(again.settings.sound, Settings::default());
}

#[test]
fn listening_never_changes_the_game() {
    let mut g = Game::new(Start::SeriesA);
    let mut plain = Start::SeriesA.sim();
    for _ in 0..600 {
        frame(&mut g, Input::default());
        mix(&mut g);
    }
    let ticks = g.sim.state().tick - plain.state().tick;
    plain.run(ticks as u32);
    assert_eq!(g.sim.serialize(), plain.serialize());
}
