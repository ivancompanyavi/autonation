//! Prints the campus's layout as JSON, for the light baker in `crates/game3d/models/bake.py`.

use autonation_client::room::{Finish, SUN_LUX, SUN_RGB, SUN_TOWARD, When, campus};
use serde_json::json;

/// About how light each floor is, for what bounces off it.
fn shade(f: Finish) -> [f32; 3] {
    match f {
        Finish::Concrete => [0.30, 0.29, 0.27],
        Finish::Polished => [0.36, 0.35, 0.33],
        Finish::Carpet => [0.10, 0.13, 0.16],
        Finish::Epoxy => [0.40, 0.45, 0.45],
        Finish::Raised => [0.42, 0.43, 0.45],
        Finish::Built => [0.45, 0.42, 0.36],
    }
}

fn main() {
    let c = campus();
    let rooms: Vec<_> = c
        .rooms
        .iter()
        .map(|r| json!({ "name": r.area.id, "lo": r.lo.to_array(), "hi": r.hi.to_array(), "floor": shade(r.finish) }))
        .collect();
    // as it is once everything is ours: nothing shut
    let pieces: Vec<_> = c
        .pieces
        .iter()
        .filter(|p| !matches!(p.when, When::ForSale(_)))
        .map(|p| json!({ "file": p.model.file, "pos": p.model.pos.to_array(), "yaw": p.model.yaw }))
        .collect();
    let lamps: Vec<_> = c
        .lamps
        .iter()
        .map(|l| json!({ "pos": l.pos.to_array(), "lumens": l.lumens, "angle": l.angle, "rgb": l.rgb }))
        .collect();
    let out = json!({
        "rooms": rooms, "pieces": pieces, "lamps": lamps,
        "sun": { "toward": SUN_TOWARD.to_array(), "lux": SUN_LUX, "rgb": SUN_RGB },
    });
    println!("{out}");
}
