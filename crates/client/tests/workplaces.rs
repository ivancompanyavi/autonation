//! The places of the client chain: what `workplaces.rs` says and the model files agree, before and after the
//! sim has a building for each.

use std::collections::HashSet;
use std::path::PathBuf;

use autonation_client::models::CELL;
use autonation_client::workplaces::{ALL, ITEMS};

fn asset(file: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../game3d/assets").join(file)
}

fn gltf(file: &str) -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(asset(file)).unwrap_or_else(|_| panic!("{file} is missing"))).unwrap()
}

#[test]
fn rigs_and_models_name_the_same_parts() {
    for w in ALL {
        let g = gltf(w.model.file);
        let nodes: HashSet<&str> = g["nodes"].as_array().unwrap().iter().filter_map(|n| n["name"].as_str()).filter(|n| n.starts_with("move_")).collect();
        let named: Vec<&str> = w.rig.iter().copied().flatten().map(|j| j.node).collect();
        assert_eq!(named.len(), named.iter().collect::<HashSet<_>>().len(), "{} moves a part twice", w.model.file);
        assert_eq!(named.into_iter().collect::<HashSet<_>>(), nodes, "{}", w.model.file);
    }
}

#[test]
fn people_and_lamps_are_inside_and_icons_exist() {
    for w in ALL {
        let half = w.cells as f32 * CELL / 2.0;
        let [x, y, z] = w.model.lamp;
        assert!(x.abs() < half && z.abs() < half && y > 0.3 && y < w.model.height, "{}: lamp", w.model.file);
        for p in w.crew {
            assert!(p.pos.x.abs() < half - 0.6 && p.pos.z.abs() < half - 0.6, "{}: somebody is in the wall", w.model.file);
            assert!((p.pos.y - 0.36).abs() < 0.01, "{}: feet on the floor", w.model.file);
        }
        assert!(asset(w.icon).exists(), "{}: run tools/icons.py", w.icon);
    }
    for (file, icon) in ITEMS {
        assert!(asset(file).exists() && asset(icon).exists(), "{file}, {icon}");
    }
}
