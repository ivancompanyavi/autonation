//! The model library's catalogue: what the Blender build noted about each reusable model
//! (`crates/game3d/models/library/`, written into `library.json`): how big it is, what of it is solid, where
//! people stand. And how the moving parts of those models move: their names say it.

use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::sync::OnceLock;

use glam::{Quat, Vec3};
use serde::Deserialize;

use crate::models::Placed;
use crate::motion::Pose;

/// What is known of one model. Metres, in the model's own directions: it looks to -Z.
#[derive(Deserialize, Debug)]
pub struct Card {
    /// what it is, in a few words
    pub about: String,
    /// the script that makes it
    pub module: String,
    pub triangles: usize,
    pub lo: [f32; 3],
    pub hi: [f32; 3],
    /// upright boxes nobody walks through: x, y, z of one corner, then of the opposite one
    pub solids: Vec<[f32; 6]>,
    /// where somebody can stand, and their yaw
    pub people: Vec<[f32; 4]>,
}

pub fn catalogue() -> &'static BTreeMap<String, Card> {
    static CARDS: OnceLock<BTreeMap<String, Card>> = OnceLock::new();
    CARDS.get_or_init(|| serde_json::from_str(include_str!("library.json")).expect("the build writes good cards"))
}

/// The card of a model file.
pub fn card(file: &str) -> Option<&'static Card> {
    catalogue().get(file.strip_prefix("models/")?.strip_suffix(".gltf")?)
}

/// Where the solid parts of a model are once it is placed: the lowest and highest corner of each. They stay
/// upright and square to the map, so a model that is not turned by quarters gets a little more than its own.
pub fn solids(at: Placed) -> Vec<(Vec3, Vec3)> {
    let turn = Quat::from_rotation_y(at.yaw);
    let Some(card) = card(at.file) else { return Vec::new() };
    let corners = |s: &[f32; 6]| {
        let all = [(s[0], s[2]), (s[0], s[5]), (s[3], s[2]), (s[3], s[5])].map(|(x, z)| turn * Vec3::new(x, 0.0, z));
        let (lo, hi) = all.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), &p| (lo.min(p), hi.max(p)));
        (at.pos + lo.with_y(s[1]), at.pos + hi.with_y(s[4]))
    };
    card.solids.iter().map(corners).collect()
}

/// Where people stand in a placed model: feet and yaw.
pub fn people(at: Placed) -> Vec<(Vec3, f32)> {
    let turn = Quat::from_rotation_y(at.yaw);
    card(at.file).map_or(Vec::new(), |c| c.people.iter().map(|p| (at.pos + turn * Vec3::new(p[0], p[1], p[2]), at.yaw + p[3])).collect())
}

/// How a part called `move_<way>_...` moves, `t` seconds into the game. `seed` keeps two of a kind apart.
pub fn motion(node: &str, t: f32, seed: f32) -> Pose {
    let way = node.strip_prefix("move_").unwrap_or(node).split('_').next().unwrap_or_default();
    let t = t + seed * 7.0;
    let wave = |seconds: f32| (t * TAU / seconds).sin();
    match way {
        "turn" => Pose { turn: Quat::from_rotation_y((t * 1.8).rem_euclid(TAU)), ..Pose::REST },
        // forwards, for whoever drives nose first
        "wheel" => Pose { turn: Quat::from_rotation_x(-(t * 6.0).rem_euclid(TAU)), ..Pose::REST },
        "slide" => Pose { shift: Vec3::X * 0.35 * wave(3.7), ..Pose::REST },
        "nod" => Pose { turn: Quat::from_rotation_x(0.22 * wave(2.9)), ..Pose::REST },
        "bob" => Pose { shift: Vec3::Y * 0.1 * wave(2.3), ..Pose::REST },
        "blink" => Pose { shown: t.rem_euclid(1.4) < 0.9, ..Pose::REST },
        _ => Pose::REST,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_card_has_its_model_and_every_part_a_way_to_move() {
        let models = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../game3d/assets/models");
        for (name, card) in catalogue() {
            let text = std::fs::read_to_string(models.join(format!("{name}.gltf"))).unwrap_or_else(|_| panic!("{name} is not built"));
            assert!(card.triangles <= 26_000, "{name} has {} triangles", card.triangles);
            for node in text.split('"').filter(|s| s.starts_with("move_")) {
                assert!((0..40).any(|k| motion(node, k as f32 * 0.31, 0.0) != Pose::REST), "{name}: nothing says how {node} moves");
            }
        }
    }

    #[test]
    fn solids_turn_with_their_model() {
        let at = |yaw| solids(Placed { file: "models/street_bench.gltf", pos: Vec3::new(10.0, 0.0, 5.0), yaw })[0];
        let ((a, b), (c, d)) = (at(0.0), at(TAU / 4.0));
        let (flat, turned) = (b - a, d - c);
        assert!((flat.x - turned.z).abs() < 1e-3 && (flat.z - turned.x).abs() < 1e-3 && flat.x > flat.z);
    }
}
