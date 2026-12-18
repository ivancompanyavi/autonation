//! Named starting worlds, used by tests, the bench and the client's capture mode.

use crate::actions::new_entity;
use crate::types::{Dir, Kind, State, Stats};

pub fn empty(seed: u64) -> State {
    State { tick: 0, rng: seed, next_id: 1, entities: Vec::new(), stats: Stats::default() }
}

fn put(s: &mut State, kind: Kind, x: i32, z: i32, dir: Dir) {
    let id = s.next_id;
    s.next_id += 1;
    s.entities.push(new_entity(id, kind, x, z, dir));
}

/// One production line: data mine, coder, reviewer (rejects to trash), Ship it.
/// Occupies x0..x0+20 and z..z+5.
pub fn line(s: &mut State, x0: i32, z: i32) {
    put(s, Kind::DataMine, x0, z, Dir::E);
    for x in x0 + 2..x0 + 6 {
        put(s, Kind::Belt, x, z, Dir::E);
    }
    put(s, Kind::Coder, x0 + 6, z, Dir::E);
    for x in x0 + 8..x0 + 12 {
        put(s, Kind::Belt, x, z, Dir::E);
    }
    put(s, Kind::Reviewer, x0 + 12, z, Dir::E);
    for x in x0 + 14..x0 + 18 {
        put(s, Kind::Belt, x, z, Dir::E);
    }
    put(s, Kind::ShipIt, x0 + 18, z, Dir::E);
    put(s, Kind::Belt, x0 + 13, z + 2, Dir::S);
    put(s, Kind::Belt, x0 + 13, z + 3, Dir::S);
    put(s, Kind::Trash, x0 + 13, z + 4, Dir::S);
}

pub fn by_name(name: &str, seed: u64) -> Option<State> {
    let mut s = empty(seed);
    match name {
        "empty" => {}
        "sample" => line(&mut s, 14, 22),
        // 16 lines, 304 entities: the spec's "200+ entities" load.
        "stress" => {
            for x0 in [2, 25] {
                for z in (1..=43).step_by(6) {
                    line(&mut s, x0, z);
                }
            }
        }
        _ => return None,
    }
    Some(s)
}
