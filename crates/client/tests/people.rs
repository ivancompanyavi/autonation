//! People's movements, headless: the skeleton matches the models, feet stay on the floor, hands reach
//! what they work with, and nobody jumps from one pose to another.

use autonation_client::models::CELL;
use autonation_client::people::{
    BONES, Body, Carry, FILES, FOUNDERS, Figure, HEIGHT, Job, MADE, SKELETON, STRIDE, bodies, founders, looks, seats, sitting, standing, visitors, walking, writing,
};
use autonation_client::{Game, Start, room};
use autonation_sim::config::{Level, building};
use autonation_sim::MachineType;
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

/// Where a model's joints are at rest, after a look at what hangs from what and at how tall it is.
fn body(file: &str) -> Body {
    let g = gltf(file);
    let nodes = g["nodes"].as_array().unwrap();
    let find = |name: &str| nodes.iter().position(|n| n["name"] == name).unwrap_or_else(|| panic!("{file} has no {name}"));
    let mut at = [Vec3::ZERO; BONES];
    for (i, b) in SKELETON.iter().enumerate() {
        let node = &nodes[find(&format!("bone_{}", b.name))];
        at[i] = b.parent.map_or(Vec3::ZERO, |p| at[p]) + Vec3::from_array(std::array::from_fn(|k| node["translation"][k].as_f64().unwrap() as f32));
        if let Some(p) = b.parent {
            let parent = &nodes[find(&format!("bone_{}", SKELETON[p].name))];
            assert!(parent["children"].as_array().unwrap().contains(&find(&format!("bone_{}", b.name)).into()), "{file}: {}", b.name);
        }
    }
    // bones bend the mesh: the skin names exactly these
    assert_eq!(g["skins"][0]["joints"].as_array().unwrap().len(), BONES, "{file}");
    let person = g["meshes"].as_array().unwrap().iter().find(|m| m["name"] == "person").unwrap();
    let top = person["primitives"].as_array().unwrap().iter().map(|p| {
        g["accessors"][p["attributes"]["POSITION"].as_u64().unwrap() as usize]["max"][1].as_f64().unwrap()
    });
    let top = top.fold(0.0, f64::max);
    assert!((top - HEIGHT as f64).abs() < 0.05, "{file} is {top} m tall");
    at
}

#[test]
fn the_models_have_this_skeleton() {
    for file in MADE {
        for (b, at) in SKELETON.iter().zip(body(file)) {
            assert!((at - b.at).length() < 1e-3, "{file}: {} is somewhere else", b.name);
        }
    }
}

/// Photographed people keep their own shoulders and arms. But every arm points where the others' do and the legs
/// are the same, or our poses would twist them and their feet miss the floor.
#[test]
fn photographed_people_have_the_bodies_we_think() {
    assert_eq!(bodies().len(), FILES.len());
    for file in FILES {
        let at = body(file);
        for (i, b) in SKELETON.iter().enumerate() {
            assert!((at[i] - bodies()[file][i]).length() < 1e-3, "{file}: {} is somewhere else than bodies.json says", b.name);
            match b.name.split('_').next().unwrap() {
                "hips" | "thigh" | "shin" | "foot" => assert!((at[i] - b.at).length() < 1e-3, "{file}: {} is somewhere else", b.name),
                "forearm" | "hand" => {
                    let p = b.parent.unwrap();
                    assert!((at[i] - at[p]).normalize().dot((b.at - SKELETON[p].at).normalize()) > 0.999, "{file}: {} points elsewhere", b.name);
                }
                _ => {}
            }
        }
    }
}

/// Whoever types, writes or holds something has their hands where the pose wants them, whatever their arms are like;
/// and arms don't jump between hanging and reaching.
#[test]
fn hands_reach_what_they_do_with_any_arms() {
    for file in FILES {
        for (name, poses) in films() {
            let quick = if name.starts_with("founder") { 4.0 } else { 1.0 };
            let busy: &[&str] = match name.as_str() {
                "stand Box" | "walk Box" => &["hand_l", "hand_r"],
                "stand Mug" | "walk Mug" | "write" => &["hand_r"],
                _ if name.starts_with("type") => &["hand_l", "hand_r"],
                _ => &[],
            };
            let mut last: Option<[Vec3; BONES]> = None;
            for (i, f) in poses.iter().enumerate() {
                let own = f.on(file).joints_of(&bodies()[file]);
                let usual = f.joints();
                for hand in busy {
                    let (is, wanted) = (own[joint(hand)], usual[joint(hand)]);
                    assert!(is.0.distance(wanted.0) < 0.015, "{file}, {name} at frame {i}: {hand} is {} m off", is.0.distance(wanted.0));
                    assert!(is.1.angle_between(wanted.1) < 0.01, "{file}, {name} at frame {i}: {hand} is turned");
                }
                let now = own.map(|j| j.0);
                if let Some(last) = last {
                    for (k, (a, b)) in last.iter().zip(&now).enumerate() {
                        assert!(a.distance(*b) * 60.0 < 7.0 * quick, "{file}, {name} at frame {i}: {} jumps {} m", SKELETON[k].name, a.distance(*b));
                    }
                }
                last = Some(now);
            }
        }
    }
}

#[test]
fn whoever_carries_something_has_it_in_their_model() {
    let has = |file: &str, what: &str| gltf(file)["nodes"].as_array().unwrap().iter().any(|n| n["name"] == what);
    for &t in MachineType::ALL.iter() {
        for w in seats(t) {
            // a post can go to anybody who is good enough for it
            let who: Vec<&str> = match building(t).posts {
                Some(p) => Level::ALL.into_iter().filter(|l| *l >= p.from).map(looks).collect(),
                None => vec![w.file],
            };
            for file in who {
                match w.job {
                    Job::Stand(carry) => assert!(carry.node().is_none_or(|n| has(file, n)), "{t:?}: {file} has no {carry:?}"),
                    Job::Board => assert!(has(file, "carry_pen"), "{t:?}: {file} has no pen"),
                    Job::Desk(_) => {}
                }
            }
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
    for t in [MachineType::Office, MachineType::Lab] {
        let Job::Desk(seat) = seats(t)[0].job else { panic!("{t:?} has desks") };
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
    for t in [MachineType::Office, MachineType::Lab, MachineType::SupportDesk] {
        let Job::Desk(seat) = seats(t)[0].job else { panic!() };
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
        if let Some(p) = building(t).posts {
            assert_eq!(seats(t).len(), p.count, "a seat for each post of {t:?}");
        }
        let half = building(t).size as f32 * CELL / 2.0;
        for w in seats(t).iter().chain(visitors(t)) {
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
