//! The company's lobby, by the road in from the west gate: where it stands, and what hangs on its back wall. A frame
//! for every client, with their logo once they are served, people against agents, what we are worth and where our
//! best model stands. Nothing here can be failed, and nothing is decided here: it reads what the sim says.
//!
//! The models are `library/lobby.py` and `lobby_board.py`; the board's parts are named there and posed here.

use autonation_sim::Entity;
use autonation_sim::clients::{OrderStage, clients_view};
use autonation_sim::config::building;
use autonation_sim::inspect::{company_view, leaderboard_view, workforce};
use autonation_sim::jobs::job_state;
use autonation_sim::types::Medal;
use glam::Vec3;

use crate::campus_guide::AreaLabel;
use crate::game::Game;
use crate::hud::Tone;
use crate::models::Placed;
use crate::motion::Pose;
use crate::row;

/// The middle of its front, which looks north, over the road.
pub const AT: Vec3 = Vec3::new(18.0, 0.0, 97.0);
/// The pavilion and its roof, which is off in the view from above.
pub(crate) const HOUSE: Placed = Placed { file: "models/campus_lobby.gltf", pos: AT, yaw: 0.0 };
pub(crate) const ROOF: Placed = Placed { file: "models/campus_lobby_roof.gltf", pos: AT, yaw: 0.0 };
const BOARD: &str = "models/lobby_board.gltf";
/// How far in the board hangs, and how high.
const WALL: Vec3 = Vec3::new(0.0, 0.62, 8.96);
/// Farther away than this (metres) nobody can read the board, so it isn't drawn.
const READABLE: f32 = 70.0;
/// Its lamps, from its front's middle.
pub(crate) const LAMPS: [Vec3; 3] = [Vec3::new(-4.6, 3.4, 5.6), Vec3::new(0.0, 3.4, 5.6), Vec3::new(4.6, 3.4, 5.6)];

/// How many clients there is a frame for (`CLIENTS` in `lobby_board.py`).
pub const FRAMES: usize = 10;
/// The shop whose job makes it a client too, with the first frame, and earns the medal.
const FIRST_JOB: &str = "agency";

/// Is there a lobby in this build? The web leaves it out, like the street it looks to.
pub const OPEN: bool = row::OPEN;

/// The board on the wall, if there is a lobby.
pub fn board() -> Option<Placed> {
    OPEN.then_some(Placed { file: BOARD, pos: Vec3::new(AT.x + WALL.x, AT.y + WALL.y, AT.z + WALL.z), yaw: 0.0 })
}

pub fn board_shows(eye: Vec3) -> bool {
    eye.distance(AT) < READABLE
}

/// What the board shows.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Reading {
    pub people: usize,
    pub agents: usize,
    /// dollars
    pub worth: f64,
    /// our place on the benchmark; none before the IPO
    pub rank: Option<usize>,
    /// frame by frame: is this client served?
    pub served: [bool; FRAMES],
    /// what the first shop's job earned
    pub medal: Option<Medal>,
}

pub fn reading(g: &mut Game) -> Reading {
    let mut served = [false; FRAMES];
    for (frame, client) in served.iter_mut().zip(clients_view(g.sim.world())) {
        *frame = matches!(client.stage, OrderStage::Teaching | OrderStage::Served);
    }
    let medal = medal_of(g, FIRST_JOB);
    served[0] |= medal.is_some();
    let w = g.sim.world();
    Reading {
        people: workforce(w).at_work,
        agents: w.state.entities.values().filter_map(Entity::as_machine).filter(|m| building(m.ty).agent.is_some()).count(),
        worth: company_view(w).valuation,
        rank: leaderboard_view(w).and_then(|b| b.standings.iter().position(|s| s.ours)).map(|i| i + 1),
        served,
        medal,
    }
}

fn medal_of(g: &Game, job: &str) -> Option<Medal> {
    job_state(g.sim.state(), job).and_then(|j| j.medal)
}

/// The segments of each figure that are lit: top, upper right, lower right, bottom, lower left, upper left, middle.
const LIT: [&str; 10] = ["012345", "12", "01346", "01236", "1256", "02356", "023456", "012", "0123456", "012356"];

/// Is segment `segment` of digit `place` (from the left, of `places`) lit when the figure says `n`? What is too long
/// for it stays at its highest.
fn lit(n: u64, places: u32, place: u32, segment: &str, at_least: u32) -> bool {
    let n = n.min(10u64.pow(places) - 1);
    let from_right = places - 1 - place;
    let unit = 10u64.pow(from_right);
    (n >= unit || from_right < at_least) && LIT[(n / unit % 10) as usize].contains(segment)
}

/// Tenths of a unit and the unit, so that four digits are enough: 1,250,000 is 12 and M.
fn short(dollars: f64) -> (u64, char) {
    let tenths = |unit: f64| (dollars.max(0.0) / unit * 10.0) as u64;
    [(1e3, 'K'), (1e6, 'M'), (1e9, 'B')].into_iter().map(|(unit, name)| (tenths(unit), name)).find(|(n, _)| *n < 10_000).unwrap_or((tenths(1e12), 'T'))
}

/// The track of people against agents, metres.
const TRACK: f32 = 4.4;

/// How a part of the board is now.
pub fn pose(node: &str, r: &Reading) -> Pose {
    let shown = |yes: bool| Pose { shown: yes, ..Pose::REST };
    let words: Vec<&str> = node.split('_').collect();
    let digit = |n: u64, places: u32, k: &str, segment: &str, at_least: u32| shown(k.parse().is_ok_and(|k| k < places && lit(n, places, k, segment, at_least)));
    match words[..] {
        ["move", "people", k, s] => digit(r.people as u64, 3, k, s, 1),
        ["move", "agents", k, s] => digit(r.agents as u64, 3, k, s, 1),
        ["move", "worth", k, s] => digit(short(r.worth).0, 4, k, s, 2),
        ["move", "unit", unit] => shown(unit.starts_with(short(r.worth).1)),
        ["move", "rank", k, s] => r.rank.map_or(shown(false), |n| digit(n as u64, 2, k, s, 1)),
        ["move", "logo", k] => shown(k.parse::<usize>().is_ok_and(|k| r.served.get(k) == Some(&true))),
        ["move", "bronze"] => shown(r.medal == Some(Medal::Bronze)),
        ["move", "silver"] => shown(r.medal == Some(Medal::Silver)),
        ["move", "gold"] => shown(r.medal == Some(Medal::Gold)),
        ["move", "mark"] => {
            // nearer to whoever there are more of; the board faces north, so the people's end is east
            let all = (r.people + r.agents) as f32;
            let share = if all > 0.0 { r.people as f32 / all } else { 0.5 };
            Pose { shift: Vec3::X * TRACK * (share - 0.5), ..Pose::REST }
        }
        _ => Pose::REST,
    }
}

/// Its name on the map.
pub(crate) fn label(g: &mut Game) -> Option<AreaLabel> {
    let served = reading(g).served.iter().filter(|s| **s).count();
    OPEN.then(|| AreaLabel { name: "Lobby".into(), detail: format!("{served} of {FRAMES} clients on the wall"), tone: Tone::Plain, at: AT })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a figure of the board says.
    fn read(figure: &str, places: usize, r: &Reading) -> String {
        (0..places)
            .map(|k| {
                let on: String = (0..7).filter(|s| pose(&format!("move_{figure}_{k}_{s}"), r).shown).map(|s| s.to_string()).collect();
                if on.is_empty() { ' ' } else { char::from_digit(LIT.iter().position(|l| *l == on).unwrap() as u32, 10).unwrap() }
            })
            .collect()
    }

    #[test]
    fn figures_read_as_what_they_are() {
        let r = |people, agents, worth| Reading { people, agents, worth, ..Reading::default() };
        assert_eq!(read("people", 3, &r(0, 0, 0.0)), "  0");
        assert_eq!(read("people", 3, &r(47, 0, 0.0)), " 47");
        assert_eq!(read("agents", 3, &r(0, 1234, 0.0)), "999");
        let worth = |d: f64| {
            let r = r(0, 0, d);
            let unit: Vec<char> = "KMBT".chars().filter(|u| pose(&format!("move_unit_{u}"), &r).shown).collect();
            (read("worth", 4, &r), unit)
        };
        assert_eq!(worth(0.0), ("  00".into(), vec!['K']));
        assert_eq!(worth(1_250_000.0), ("  12".into(), vec!['M']));
        assert_eq!(worth(999_999.0), ("9999".into(), vec!['K']));
        assert_eq!(worth(48_700_000_000.0), (" 487".into(), vec!['B']));
        assert_eq!(worth(9e18), ("9999".into(), vec!['T']));
        assert_eq!(read("rank", 2, &r(0, 0, 0.0)), "  ");
        assert_eq!(read("rank", 2, &Reading { rank: Some(3), ..Reading::default() }), " 3");
    }

    #[test]
    fn the_mark_stands_nearer_to_whoever_there_are_more_of() {
        let at = |people, agents| pose("move_mark", &Reading { people, agents, ..Reading::default() }).shift.x;
        assert_eq!((at(0, 0), at(5, 5)), (0.0, 0.0));
        assert_eq!((at(9, 0), at(0, 9)), (TRACK / 2.0, -TRACK / 2.0));
    }

    /// Every moving part of the model is one that is known here, and every digit is there.
    #[test]
    fn the_board_has_the_parts_that_are_posed() {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../game3d/assets").join(BOARD);
        let gltf: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        let names: Vec<&str> = gltf["nodes"].as_array().unwrap().iter().filter_map(|n| n["name"].as_str()).filter(|n| n.starts_with("move_")).collect();
        let some = [(888, 888.8e3, Medal::Bronze), (111, 111.1e6, Medal::Silver), (0, 8e8, Medal::Gold), (555, 55.5e9, Medal::Gold), (222, 222.2e12, Medal::Gold)]
            .map(|(n, worth, medal)| Reading { people: n, agents: n, worth, rank: Some(n % 100), served: [n == 888; FRAMES], medal: Some(medal) });
        for n in names.iter().filter(|n| !["move_mark", "move_point"].contains(n)) {
            assert!(some.iter().any(|r| pose(n, r).shown) && some.iter().any(|r| !pose(n, r).shown), "{n} never changes");
        }
        for (figure, places) in [("people", 3), ("agents", 3), ("worth", 4), ("rank", 2)] {
            for k in 0..places {
                assert!((0..7).all(|s| names.contains(&format!("move_{figure}_{k}_{s}").as_str())), "{figure} {k}");
            }
        }
        assert_eq!(autonation_sim::config::NAMED_CLIENTS.len(), FRAMES);
        assert!((0..FRAMES).all(|k| names.contains(&format!("move_logo_{k}").as_str())));
    }
}
