//! Prints named poses of people as JSON, for pictures made in Blender (`crates/game3d/tools/icons.py`):
//! `{name: {"hips": [x, y, z], "turns": [[x, y, z, w], ...], "carrying": "carry_mug" or null}}`, joints in the order of
//! `people::SKELETON`.
//! With a model file they are as that person has them (`Figure::on`).
//!   cargo run -q -p autonation-client --example poses [models/person_photo_senior.gltf] > poses.json

use autonation_client::people::{Carry, Figure, Job, seats, sitting, standing, walking, writing};
use autonation_sim::MachineType;

fn main() {
    let desk = |t: MachineType| match seats(t)[0].job {
        Job::Desk(seat) => seat,
        _ => unreachable!("{t:?} has a desk"),
    };
    let poses: Vec<(&str, Figure)> = vec![
        ("stand", standing(1.0, Carry::Nothing)),
        ("stand_box", standing(1.0, Carry::Box)),
        ("stand_laptop", standing(1.0, Carry::Laptop)),
        ("stand_mug", standing(5.0, Carry::Mug)),
        ("sip", standing(1.6, Carry::Mug)),
        ("walk_0", walking(0.0, 1.0, Carry::Nothing)),
        ("walk_1", walking(0.15, 1.0, Carry::Nothing)),
        ("walk_2", walking(0.3, 1.0, Carry::Nothing)),
        ("walk_3", walking(0.42, 1.0, Carry::Nothing)),
        ("walk_box", walking(0.6, 1.0, Carry::Box)),
        ("type", sitting(desk(MachineType::Office), 2.0, 1.0)),
        ("type_stool", sitting(desk(MachineType::Lab), 2.0, 1.0)),
        ("rest", sitting(desk(MachineType::Office), 2.0, 0.0)),
        ("write", writing(2.0, 1.0)),
    ];
    let file = std::env::args().nth(1).unwrap_or_default();
    let out: serde_json::Map<String, serde_json::Value> = poses
        .into_iter()
        .map(|(name, f)| (name, f.on(&file)))
        .map(|(name, f)| {
            let turns: Vec<[f32; 4]> = f.turns.iter().map(|q| q.to_array()).collect();
            (name.to_string(), serde_json::json!({ "hips": f.hips.to_array(), "turns": turns, "carrying": f.carrying.node() }))
        })
        .collect();
    println!("{}", serde_json::Value::Object(out));
}
