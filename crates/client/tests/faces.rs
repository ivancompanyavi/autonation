//! Faces, headless: the models can do what `faces` asks of them, people blink now and then, and a mouth moves with the
//! words and rests after them.

use autonation_client::faces::{SHAPES, face, takes};
use autonation_client::people::files;
use autonation_client::saves::Memory;
use autonation_client::{Command, Game, Input, Start, cast, crowd::Who, row, talk};

const MOUTH: std::ops::Range<usize> = 1..5;
const TEXT: &str = "Good morning. Would you like a job, by any chance?";

#[test]
fn every_model_has_these_shapes() {
    for file in files() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../game3d/assets").join(file);
        let g: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let face = g["meshes"].as_array().unwrap().iter().find(|m| m["name"] == "face").unwrap_or_else(|| panic!("{file} has no face"));
        assert_eq!(face["extras"]["targetNames"], serde_json::json!(SHAPES), "{file}");
        for p in face["primitives"].as_array().unwrap() {
            assert_eq!(p["targets"].as_array().unwrap().len(), SHAPES.len(), "{file}");
        }
    }
}

#[test]
fn people_blink_now_and_then_and_not_together() {
    let shut = |seed: f32| (0..60 * 60).filter(|i| face(*i as f32 / 60.0, seed, None)[0] > 0.9).count();
    for seed in 0..36 {
        let frames = shut(seed as f32);
        assert!((40..240).contains(&frames), "eyes shut for {frames} frames of a minute");
    }
    let both = (0..3600).filter(|i| (0..2).all(|s| face(*i as f32 / 60.0, s as f32, None)[0] > 0.5)).count();
    assert!(both < 60, "{both}");
}

#[test]
fn a_mouth_moves_with_the_words_and_then_rests() {
    let long = takes(TEXT);
    assert!((2.0..6.0).contains(&long), "{long} s for {TEXT}");
    let at = |t: f32| face(t, 0.0, Some((TEXT, t)));
    let mut last = at(0.0);
    let (mut most, mut moved) = (0.0f32, 0);
    for i in 1..=(long * 60.0) as usize + 60 {
        let now = at(i as f32 / 60.0);
        for k in 0..SHAPES.len() {
            assert!((0.0..=1.0).contains(&now[k]));
            assert!((now[k] - last[k]).abs() < 0.25, "{} jumps at frame {i}", SHAPES[k]);
        }
        most = most.max(now[1]);
        moved += usize::from(now[MOUTH] != last[MOUTH]);
        last = now;
    }
    assert!(most > 0.15 && moved > 60, "{most}, {moved}");
    assert_eq!(last[MOUTH], [0.0; 4], "all is said");
    assert_eq!(face(9.0, 0.0, None)[MOUTH], [0.0; 4], "nobody talks to themselves");
}

#[test]
fn only_whoever_talks_moves_their_lips() {
    let mut g = Game::new(Start::Sandbox(1));
    g.player.feet = row::BEFORE_MR_HIRE;
    let who = |id: &str| Who::Passer((0..row::people_count()).find(|&i| cast::at(row::spot(i)).id == id).unwrap());
    let (hire, other) = (who("mr-hire"), who("jobseeker"));
    assert!(talk::meet(&mut g, hire));
    assert_ne!(talk::face(&g, hire)[MOUTH], [0.0; 4]);
    assert_eq!(talk::face(&g, other)[MOUTH], [0.0; 4]);
    // asked something else, he begins again
    let said = talk::face(&g, hire);
    g.frame(&Input { dt: 1.0 / 60.0, commands: vec![Command::Answer(0)], ..Input::default() }, &mut Memory::default());
    assert_ne!(talk::face(&g, hire), said);
}

/// Nobody on the street looks like somebody else there, nor like the founder, who is the player.
#[test]
fn everybody_on_the_street_has_a_face_of_their_own() {
    let mut looks: Vec<&str> = cast::CAST.iter().map(|c| c.look).collect();
    assert!(!looks.contains(&autonation_client::people::FOUNDER));
    let all = looks.len();
    looks.sort();
    looks.dedup();
    assert_eq!(looks.len(), all);
}
