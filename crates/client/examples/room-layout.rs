//! Prints the Garage's layout as JSON, for the light baker in `crates/game3d/models/bake.py`.

use autonation_client::room;
use serde_json::json;

fn main() {
    let r = room::garage();
    let (lo, hi) = room::inner();
    let pieces: Vec<_> =
        r.pieces.iter().map(|p| json!({ "file": p.model.file, "pos": p.model.pos.to_array(), "yaw": p.model.yaw })).collect();
    let lamps: Vec<_> = r
        .lamps
        .iter()
        .map(|l| json!({ "pos": l.pos.to_array(), "lumens": l.lumens, "angle": l.angle, "rgb": l.rgb }))
        .collect();
    let out = json!({
        "lo": [lo.x, 0.0, lo.y], "hi": [hi.x, room::ROOF, hi.y],
        "sun": { "toward": room::SUN_TOWARD.to_array(), "lux": room::SUN_LUX, "rgb": room::SUN_RGB },
        "pieces": pieces, "lamps": lamps,
    });
    println!("{out}");
}
