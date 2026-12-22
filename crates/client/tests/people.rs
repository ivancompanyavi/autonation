//! People's movements, headless: the skeleton matches the models, feet stay on the floor, hands reach
//! what they work with, and nobody jumps from one pose to another.

use autonation_client::models::CELL;
use autonation_client::people::{
    BONES, Carry, FILES, FOUNDERS, Figure, HEIGHT, Job, SKELETON, STRIDE, crew, founders, hired, sitting, standing, walking, writing,
};
use autonation_client::{Game, Start, room};
use autonation_sim::config::building;
use autonation_sim::{ItemKind, MachineType};
use glam::{Vec2, Vec3};

fn gltf(file: &str) -> serde_json::Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../game3d/assets").join(file);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn joint(name: &str) -> usize {
    SKELETON.iter().position(|b| b.name == name).unwrap()
}

fn at(f: &Figure, name: &str) -> Vec3 {
    f.joints()[joint(name)].0
}

#[test]
fn the_models_have_this_skeleton() {
    for file in FILES {
        let g = gltf(file);
        let nodes = g["nodes"].as_array().unwrap();
        let find = |name: &str| nodes.iter().position(|n| n["name"] == name).unwrap_or_else(|| panic!("{file} has no {name}"));
        for b in &SKELETON {
            let node = &nodes[find(&format!("bone_{}", b.name))];
            let t: [f32; 3] = std::array::from_fn(|i| node["translation"][i].as_f64().unwrap() as f32);
            let from = b.parent.map_or(Vec3::ZERO, |p| SKELETON[p].at);
            assert!((Vec3::from_array(t) - (b.at - from)).length() < 1e-3, "{file}: {} is somewhere else", b.name);
            if let Some(p) = b.parent {
                let parent = &nodes[find(&format!("bone_{}", SKELETON[p].name))];
                assert!(parent["children"].as_array().unwrap().contains(&find(&format!("bone_{}", b.name)).into()), "{file}: {}", b.name);
            }
        }
        // bones bend the mesh: the skin names exactly these
        assert_eq!(g["skins"][0]["joints"].as_array().unwrap().len(), BONES, "{file}");
        let top = g["accessors"].as_array().unwrap().iter().filter(|a| a["type"] == "VEC3").filter_map(|a| a["max"][1].as_f64()).fold(0.0, f64::max);
        assert!((top - HEIGHT as f64).abs() < 0.05, "{file} is {top} m tall");
    }
}

#[test]
fn whoever_carries_something_has_it_in_their_model() {
    let has = |file: &str, what: &str| gltf(file)["nodes"].as_array().unwrap().iter().any(|n| n["name"] == what);
    let node = |c: Carry| match c {
        Carry::Nothing => None,
        Carry::Box => Some("carry_box"),
        Carry::Laptop => Some("carry_laptop"),
        Carry::Mug => Some("carry_mug"),
    };
    for (file, carry) in [ItemKind::Junior, ItemKind::Intermediate, ItemKind::Senior].into_iter().filter_map(hired) {
        assert!(node(carry).is_none_or(|n| has(file, n)), "{file} has no {carry:?}");
    }
    for w in MachineType::ALL.iter().flat_map(|&t| crew(t)) {
        match w.job {
            Job::Stand(carry) => assert!(node(carry).is_none_or(|n| has(w.file, n)), "{} has no {carry:?}", w.file),
            Job::Board => assert!(has(w.file, "carry_pen"), "{} has no pen", w.file),
            Job::Desk(_) => {}
        }
    }
    assert!(has(FOUNDERS[0], "carry_pen") && has(FOUNDERS[1], "carry_mug"));
}

/// Every pose over some seconds, as (what, time, pose).
fn films() -> Vec<(String, Vec<Figure>)> {
    let film = |name: &str, f: &dyn Fn(f32) -> Figure| (name.to_string(), (0..1800).map(|i| f(i as f32 / 60.0)).collect());
    let mut out = vec![film("write", &|t| writing(t, 1.0))];
    for c in [Carry::Nothing, Carry::Box, Carry::Laptop, Carry::Mug] {
        out.push(film(&format!("stand {c:?}"), &|t| standing(t, c)));
        out.push(film(&format!("walk {c:?}"), &|t| walking(t, t, c)));
    }
    for t in [MachineType::Office, MachineType::BugBash] {
        let Job::Desk(seat) = crew(t)[0].job else { panic!("{t:?} has desks") };
        out.push(film(&format!("type {t:?}"), &|t| sitting(seat, t, 1.0)));
        out.push(film(&format!("rest {t:?}"), &|t| sitting(seat, t, 0.0)));
    }
    for i in 0..2 {
        out.push(film(&format!("founder {i}"), &|t| founders(t * 4.0)[i].figure));
    }
    out
}

#[test]
fn nobody_sinks_stretches_or_jumps() {
    for (name, poses) in films() {
        // four times as fast on the founders' film
        let quick = if name.starts_with("founder") { 4.0 } else { 1.0 };
        let mut last: Option<[Vec3; BONES]> = None;
        for (i, f) in poses.iter().enumerate() {
            let joints = f.joints();
            for (k, (p, q)) in joints.iter().enumerate() {
                assert!(p.is_finite() && (q.length() - 1.0).abs() < 1e-3, "{name} at frame {i}: {}", SKELETON[k].name);
                if let Some(parent) = SKELETON[k].parent {
                    let made = SKELETON[k].at.distance(SKELETON[parent].at);
                    assert!((p.distance(joints[parent].0) - made).abs() < 1e-3, "{name} at frame {i}: {} came off", SKELETON[k].name);
                }
            }
            for foot in ["foot_l", "foot_r"] {
                let y = joints[joint(foot)].0.y;
                assert!(y > 0.07, "{name} at frame {i}: {foot} is {y} m over the floor");
            }
            let now = joints.map(|j| j.0);
            if let Some(last) = last {
                for (k, (a, b)) in last.iter().zip(&now).enumerate() {
                    // 7 m/s is a hand or a foot in a hurry
                    assert!(a.distance(*b) * 60.0 < 7.0 * quick, "{name} at frame {i}: {} jumps {} m", SKELETON[k].name, a.distance(*b));
                }
            }
            last = Some(now);
        }
    }
}

#[test]
fn a_foot_on_the_ground_stays_where_it_is() {
    // Walk forward `STRIDE` metres a cycle: while a foot carries the body it must not slide.
    let mut slid = 0.0f32;
    for i in 0..30 {
        let world = |c: f32| at(&walking(c, 0.0, Carry::Nothing), "foot_l").z - c * STRIDE;
        // flat on the ground, between the heel landing and the heel rising
        let c = 0.05 + 0.3 * i as f32 / 30.0;
        slid = slid.max((world(c) - world(0.05)).abs());
    }
    assert!(slid < 0.02, "the foot slides {slid} m");
    // and both feet are never in the air
    for i in 0..100 {
        let f = walking(i as f32 / 100.0, 0.0, Carry::Nothing);
        assert!(at(&f, "foot_l").y.min(at(&f, "foot_r").y) < 0.12);
    }
}

#[test]
fn hands_reach_the_work() {
    for t in [MachineType::Office, MachineType::BugBash, MachineType::Hackathon] {
        let Job::Desk(seat) = crew(t)[0].job else { panic!() };
        for i in 0..200 {
            let f = sitting(seat, i as f32 * 0.1, 1.0);
            for tips in ["tips_l", "tips_r"] {
                let p = at(&f, tips);
                assert!((p - seat.keys).length() < 0.2 && p.y > seat.keys.y - 0.02, "{t:?}: {tips} at {p}, the keys at {}", seat.keys);
            }
        }
    }
    // the pen is at the board, half a metre away
    for i in 0..200 {
        let z = at(&writing(i as f32 * 0.1, 1.0), "tips_r").z;
        assert!((-0.52..-0.36).contains(&z), "the hand is {} m in front", -z);
    }
}

#[test]
fn jobs_for_people_have_people() {
    for t in MachineType::ALL {
        // an agent is a robot, part of its model; every other job is somebody's
        let robot = matches!(t, MachineType::Coder | MachineType::Reviewer);
        if building(t).crew.is_some() && !robot {
            assert!(!crew(t).is_empty(), "nobody works at {t:?}");
        }
        let half = building(t).size as f32 * CELL / 2.0;
        for w in crew(t) {
            assert!(w.pos.x.abs() < half && w.pos.z.abs() < half && w.pos.y >= 0.0, "{t:?}");
        }
    }
}

#[test]
fn founders_keep_to_the_aisle_and_walk_without_jumps() {
    let mut last = founders(0.0).map(|f| f.pos);
    let mut far = [last; 2];
    for i in 1..60 * 180 {
        let now = founders(i as f32 / 60.0);
        for (k, f) in now.iter().enumerate() {
            assert!(room::indoors(f.pos), "outside at {}", f.pos);
            // nothing can be built there: the grid starts at 0
            assert!(f.pos.z < -0.2, "founder {k} walks where a building can stand: {}", f.pos);
            assert!(f.pos.distance(last[k]) * 60.0 < 1.6, "founder {k} jumps at {} s", i as f32 / 60.0);
            last[k] = f.pos;
            far[0][k] = far[0][k].min(f.pos);
            far[1][k] = far[1][k].max(f.pos);
        }
    }
    assert!(far[1][1].x - far[0][1].x > 20.0, "the second one does the rounds");
}

#[test]
fn a_new_game_opens_on_the_founders() {
    let g = Game::new(Start::Tutorial(1));
    let (eye, turn) = g.camera();
    for f in founders(0.0) {
        let to = (turn.inverse() * (f.pos + Vec3::Y * 1.2 - eye)).normalize();
        assert!(to.z < -0.7, "in front of the player: {to}");
        assert!(f.pos.distance(eye) < 23.0, "near enough to see");
    }
    // the player starts clear of everything
    assert!(!room::blocked(Vec2::new(eye.x, eye.z), 0.0, 0.35, room::Deeds::ALL));
}
