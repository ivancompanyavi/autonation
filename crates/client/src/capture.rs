//! Start-up options and named viewpoints, so CI can take the same screenshots on every change.
//! The adapter reads `key=value` options from the page URL (web) or `--key=value` arguments.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Vec2, Vec3};

use autonation_sim::config::{AREAS, MILESTONES, PRODUCTS, SPRINTS, TICKS_PER_SECOND, building};
use autonation_sim::copies::copy_from;
use autonation_sim::inspect::posts_view;
use autonation_sim::{ActionKind, EntityType, MachineType};

use crate::glossary::Subject;
use crate::crowd::Who;
use crate::game::{Game, HALL_LINE, Panel, Start, View, bounds_of};
use crate::gear::{self, Copier};
use crate::guidance;
use crate::keys::Bind;
use crate::menu::{Home, Menu, Page};
use crate::models::CELL;
use crate::place::LEVEL_HEIGHT;
use crate::player::{Overhead, Player};
use crate::room;
use crate::row::MIDDLE;
use crate::run::Aim;
use crate::settings::Tab;
use crate::talk;

#[derive(Clone, Debug, PartialEq)]
pub struct Params {
    /// how the game starts: tutorial (default), sandbox, sample, garage, seed, halls, after-ipo, junctions, test-map
    pub start: Start,
    /// ticks to run before the first frame
    pub warmup: u32,
    /// a viewpoint name: the world freezes there for a screenshot
    pub capture: Option<String>,
    /// with a viewpoint: the interface to show over it (one of `INTERFACES`); none otherwise
    pub ui: Option<String>,
    /// nothing in particular was asked for: open on the title screen
    pub title: bool,
}

impl Params {
    /// From an option lookup (`scenario`, `seed`, `ticks`, `capture`).
    pub fn read(get: impl Fn(&str) -> Option<String>) -> Params {
        let seed = get("seed").and_then(|s| s.parse().ok()).unwrap_or(1);
        let capture = get("capture");
        let scenario = get("scenario").unwrap_or_else(|| match capture.as_deref() {
            // the garage viewpoints look at the people-run Garage line
            // the empty Garage of a new game
            Some(view) if view == "garage-start" || view == "campus-shut" || view == "garage-south" || view.starts_with("opening-") => "tutorial".into(),
            // the company line stands on four areas
            Some(view) if view == "campus-lift" => "products".into(),
            Some(view) if view.starts_with("test-map") || view.starts_with("map-test") => "test-map".into(),
            Some(view) if view.starts_with("campus") || view.starts_with("map-") => "company".into(),
            Some(view) if view.starts_with("garage") || view.starts_with("row-") || view == "title" => "garage".into(),
            Some(view) if view.starts_with("ai-lab") => "seed".into(),
            Some(view) if view.starts_with("product") => "products".into(),
            Some(view) if view.starts_with("company") => "company".into(),
            Some(view) if view.starts_with("halls") => "halls".into(),
            Some(view) if view.starts_with("after-ipo") => "after-ipo".into(),
            Some(view) if view.starts_with("junctions") => "junctions".into(),
            Some("agency-empty") => "agency".into(),
            Some(view) if view.starts_with("agency") => "agency-line".into(),
            Some(_) => "sample".into(),
            None => "tutorial".into(),
        });
        let start = Start::from_name(&scenario, seed).unwrap_or(Start::Tutorial(seed));
        let warmup = get("ticks").and_then(|s| s.parse().ok()).unwrap_or(if capture.is_some() { 2400 } else { 0 });
        let ui = get("ui").filter(|_| capture.is_some());
        let title = ["scenario", "capture", "ticks", "seed", "soak"].iter().all(|k| get(k).is_none());
        Params { start, warmup, capture, ui, title }
    }

    /// Screenshots of the world: no crosshair, help or hotbar on screen.
    pub fn recording(&self) -> bool {
        self.capture.is_some() && self.ui.is_none()
    }
}

/// The viewpoints `capture.mjs` takes, in order.
pub const VIEWPOINTS: [&str; 93] = [
    "title",
    "garage",
    "garage-start",
    "garage-floor",
    "garage-gate",
    "garage-sign",
    "garage-yard",
    "garage-desk",
    "garage-riders",
    "line",
    "copilot",
    "people",
    "ship",
    "power",
    "smoke",
    "server",
    "ai-lab",
    "products-desk",
    "products-app",
    "products-bench",
    "products-platform",
    "company-demos",
    "company-rig",
    "company-board",
    "halls",
    "halls-power",
    "halls-gpus",
    "halls-swarm",
    "after-ipo",
    "after-ipo-demo",
    "junctions",
    "junctions-run",
    "test-map-garage",
    "test-map-hall",
    "test-map-annex",
    "test-map-yard",
    "test-map-demo",
    "map-test-ground",
    "map-test-upper",
    "campus-shut",
    "campus-hall",
    "campus-stairs",
    "campus-floor",
    "campus-bridge",
    "campus-annex",
    "campus-data",
    "campus-yard",
    "campus-lift",
    "campus-street",
    "campus-lawn",
    "campus-window",
    "campus-town",
    "row-gate",
    "row-street",
    "row-street-5",
    "row-square",
    "row-square-5",
    "row-shops",
    "row-shops-5",
    "row-shops-2",
    "row-talk",
    "row-talk-3",
    "row-hire",
    "row-accelerator",
    "row-clients-5",
    "row-face",
    "agency-empty",
    "agency-room",
    "agency-line",
    "agency-shop",
    "agency-meter",
    "agency-bot",
    "lobby",
    "lobby-wall",
    "gear-scooter",
    "gear-copier",
    "map",
    "map-ground",
    "map-upper",
    "map-drone",
    "garage-south",
    "opening-office",
    "opening-packing",
    "opening-laptops",
    "opening-note",
    "opening-folder",
    "opening-readme",
    "opening-choice",
    "opening-hello",
    "opening-hello@2.6",
    "opening-sign",
    "opening-row",
    "opening-garage",
];

/// Metres from cell coordinates.
fn m(x: f32, y: f32) -> Vec3 {
    Vec3::new(x * CELL, 0.0, y * CELL)
}

/// The same on the upper floor.
fn up(x: f32, y: f32) -> Vec3 {
    m(x, y).with_y(LEVEL_HEIGHT)
}

/// Put the camera at a named viewpoint (made for the Series A sample line, `garage*` for the Garage line, `junctions*` for the belt junctions). False if unknown.
pub fn apply_viewpoint(g: &mut Game, name: &str) -> bool {
    // Cells of the sample lines in the office hall.
    let hall = |x: f32, y: f32| m(x + 23.0 + HALL_LINE.0 as f32, y + HALL_LINE.1 as f32);
    let walk = |feet: Vec3, yaw: f32, pitch: f32| (View::Walk, Some(Player::at(feet, yaw, pitch)));
    let (view, player) = match name {
        // The whole Garage from its south-east corner.
        "garage" => walk(m(19.6, 10.2), 0.85, 0.05),
        // Where a new game opens.
        "garage-start" => walk(room::WELCOME.0, room::WELCOME.1, room::WELCOME.2),
        // Before the south gate, under the company's sign.
        "garage-south" => walk(Vec3::new(50.0, 0.0, 58.0), 0.12, 0.2),
        // The shots of the opening, each at one moment of it.
        _ if name.starts_with("opening-") => return g.hold_opening(name),
        // Close to the lounge and the north wall.
        "garage-floor" => walk(m(9.9, 1.5), -0.95, 0.0),
        // The east gate, with daylight on the floor.
        "garage-gate" => walk(m(12.5, 8.6), -1.1, 0.04),
        // South of the line, looking at the buildings, who works in them and the sign.
        "garage-sign" => walk(m(9.0, 9.2), 0.12, 0.03),
        // The same place, turned so that the sign stands clear of the title's column at the left.
        "title" => walk(m(9.4, 9.2), 0.3, 0.03),
        // Outside, looking back at the building and its east gate.
        "garage-yard" => walk(m(30.0, 8.5), 1.25, 0.08),
        // Over the shoulder of whoever sits in the office, at their screen.
        "garage-desk" => walk(m(9.17, 3.13), -2.22, -0.33),
        // Along the belts of the line, from one of its ends.
        "garage-riders" => walk(m(12.5, 4.6), 1.05, -0.1),
        // From the south end, looking north over the whole line.
        "line" => walk(hall(12.0, 14.0), 0.0, -0.08),
        // At the Copilot office: a person and a robot helper at one desk.
        "copilot" => walk(hall(6.8, 8.2), 0.15, -0.3),
        // The people's end of the line.
        "people" => walk(hall(11.0, 7.6), 0.0, -0.06),
        // The shipping dock from its loading side, with the build room behind it.
        "ship" => walk(hall(26.6, 9.4), 0.95, 0.06),
        // The generator, its coal and its smoke.
        "power" => walk(hall(6.75, 11.2), 2.14, 0.22),
        // From the yard: the generator's smoke over the roof.
        "smoke" => walk(hall(5.0, 25.0), 0.12, 0.2),
        // The front of the server room.
        "server" => walk(hall(11.4, 10.2), 1.9, 0.08),
        // The AI lab, and the AI features on their way to the shipping dock.
        "ai-lab" => walk(m(34.3, 7.5), 0.86, 0.04),
        // The buildings of Series A and B: the build rooms that make integrations and apps in the hall, the Eval bench
        // over it, and the one that makes platforms in the annex.
        "products-desk" => walk(m(43.7, 14.9), 0.94, 0.05),
        "products-app" => walk(m(52.6, 11.0), 0.89, 0.09),
        "products-bench" => walk(up(43.6, 7.3), 0.86, 0.06),
        "products-platform" => walk(up(72.5, 9.7), 0.77, 0.12),
        // Series C: the demo agent pods over the hall; the lab of agent suites and the
        // Boardroom in the annex.
        "company-demos" => walk(up(53.0, 5.3), 1.2, 0.02),
        "company-rig" => walk(up(70.0, 6.5), -0.5, 0.14),
        "company-board" => walk(up(64.9, 5.5), -1.05, 0.1),
        // The shutters between the Garage and the hall, before it is bought.
        "campus-shut" => walk(m(15.0, 7.2), -1.2, 0.05),
        // Each place from a corner, and the ways between them.
        // In front of the lift that brings the code down to the hall.
        "campus-lift" => walk(m(36.6, 12.6), 0.75, 0.0),
        "campus-hall" => walk(m(47.5, 19.6), 0.6, 0.0),
        "campus-stairs" => walk(m(24.5, 2.0), -1.0, 0.14),
        "campus-floor" => walk(up(54.5, 20.1), 0.95, 0.05),
        "campus-bridge" => walk(up(53.6, 9.5), -1.5, 0.02),
        "campus-annex" => walk(up(87.5, 20.1), 0.95, 0.05),
        "campus-data" => walk(m(54.5, 53.8), 0.95, 0.05),
        "campus-yard" => walk(m(61.5, 36.0), 0.75, 0.13),
        // The last rounds' buildings in the yard, from its south-east corner; the turbine hall; the GPU hall;
        // the swarm, its manager and the smart splitter that feeds the reviewers.
        "halls" => walk(m(49.5, 37.0), 0.9, 0.04),
        "halls-power" => walk(m(33.3, 28.4), 0.8, 0.2),
        "halls-gpus" => walk(m(36.0, 35.0), 1.2, 0.08),
        "halls-swarm" => walk(m(45.6, 36.2), 0.42, 0.06),
        // After the IPO: the hive and its manager, and the demo agent pod between them and the shipping dock.
        "after-ipo" => walk(m(38.4, 34.8), 0.42, 0.02),
        "after-ipo-demo" => walk(m(55.8, 38.4), 0.36, 0.02),
        // What lies outside: the street behind the Garage, the lawn and its trees, the town from a window
        // upstairs, and over the yard towards the towers in the east.
        "campus-street" => walk(m(20.6, -3.3), 0.95, 0.12),
        "campus-lawn" => walk(m(9.0, 45.0), 0.6, 0.08),
        "campus-window" => walk(up(25.0, 2.9), 1.35, 0.06),
        "campus-town" => walk(m(70.0, 46.0), -1.15, 0.12),
        // Merger, smart splitter and splitter, from the south-east.
        "junctions" => walk(hall(12.6, 9.7), 0.62, -0.1),
        // The test map: where it begins, and its other rooms from a corner.
        "test-map-garage" => walk(m(18.6, 9.3), 0.85, -0.05),
        "test-map-hall" => walk(m(47.5, 19.6), 0.6, 0.0),
        "test-map-annex" => walk(up(87.5, 20.1), 0.95, 0.05),
        "test-map-yard" => walk(m(49.5, 37.0), 0.9, 0.04),
        // Somebody shows a feature to its client in the demo room.
        "test-map-demo" => walk(m(33.75, 4.0), 1.57, 0.0),
        // Free floor in front of the player, to lay a belt on (`ui=run`).
        "junctions-run" => walk(hall(15.5, 14.2), 0.25, -0.13),
        // Runway Row: from the campus's gate, down the street, on its square and at the shops. A number at the
        // end is how many funding rounds have closed (none without it).
        _ if name.starts_with("row-") => {
            let (place, closed) = name.rsplit_once('-').and_then(|(place, n)| Some((place, n.parse().ok()?))).unwrap_or((name, 0));
            g.sim.state_mut().milestones_reached = MILESTONES.iter().take(closed).map(|m| m.index).collect();
            let at = |x: f32, z: f32| Vec3::new(x, 0.0, z);
            match place {
                "row-gate" => walk(at(-8.0, MIDDLE), FRAC_PI_2, 0.06),
                "row-street" => walk(at(-37.0, 94.6), 1.47, 0.1),
                "row-square" => walk(at(-97.0, 95.0), 1.42, 0.14),
                // At the door of the agency, before Mr Hire; `ui=talk` talks to him.
                "row-talk" => walk(crate::row::BEFORE_MR_HIRE, PI, -0.05),
                // Him from head to toe, and his face as close as one can stand.
                "row-hire" => walk(at(-44.2, 96.65), PI, -0.24),
                "row-face" => walk(at(-44.2, 98.35), PI, 0.0),
                // Where the pitches are held (`ui=pitch`), and the clients who wait outside their old shops.
                "row-accelerator" => walk(at(-110.2, 88.9), 1.57, 0.0),
                "row-clients" => {
                    // only a company has clients
                    (g.sim.state_mut().campaign, g.sim.state_mut().tutorial.done) = (true, true);
                    walk(at(-94.0, 91.5), -1.0, 0.0)
                }
                "row-shops" => walk(at(-52.0, 95.0), 0.75, 0.06),
                _ => return false,
            }
        }
        // The employment agency: its back room from both ends, close to the line, and the way in through the shop.
        "agency-empty" | "agency-room" => walk(Vec3::new(-50.9, 0.0, 104.3), -2.35, -0.22),
        "agency-line" => walk(Vec3::new(-44.5, 0.0, 115.6), 0.35, -0.42),
        "agency-meter" => walk(Vec3::new(-47.2, 0.0, 110.4), 2.95, 0.02),
        "agency-bot" => walk(Vec3::new(-46.4, 0.0, 107.3), 2.58, -0.42),
        "agency-shop" => walk(Vec3::new(-45.4, 0.0, 98.6), std::f32::consts::PI, 0.0),
        // The company's lobby from the road, and the board on its wall.
        "lobby" => walk(Vec3::new(27.0, 0.0, 87.5), 2.45, 0.08),
        "lobby-wall" => walk(Vec3::new(17.4, 0.0, 99.6), PI, 0.03),
        // On the scooter, by the yard; a line in the copy machine's hands (`ui=copy`), over free floor.
        "gear-scooter" => {
            g.riding = true;
            walk(Vec3::new(52.0, 0.0, 94.0), FRAC_PI_2, -0.28)
        }
        "gear-copier" => walk(hall(15.5, 14.2), 0.25, -0.2),
        // Close over the hall: what the drone builds from.
        "map-drone" => {
            g.overhead = Overhead { distance: 75.0, pitch: 0.95, ..Overhead::frame(hall(4.0, 0.0), hall(20.0, 14.0)) };
            (View::Overhead, None)
        }
        "map-ground" | "map-upper" | "map-test-ground" | "map-test-upper" => {
            let y = if name.ends_with("upper") { LEVEL_HEIGHT } else { 0.0 };
            g.overhead = Overhead::frame(Vec3::new(20.0, y, 0.0), Vec3::new(330.0, y, 210.0));
            (View::Overhead, None)
        }
        "map" => {
            if let Some((lo, hi)) = bounds_of(&g.sim) {
                g.overhead = Overhead::frame(lo - Vec3::splat(2.0).with_y(0.0), hi + Vec3::splat(2.0).with_y(0.0));
            }
            (View::Overhead, None)
        }
        _ => return false,
    };
    g.view = view;
    if let Some(p) = player {
        g.player = p;
    }
    true
}

/// What `ui=` can show over a viewpoint: the HUD on foot, with every key, with something in hand,
/// with a belt half laid, each window, four of the guidance's cards, and the menus.
pub const INTERFACES: [&str; 32] = [
    "play", "talk", "errand", "pitch", "frames", "keys", "hand", "run", "build", "machine", "hire", "research", "clients", "glossary", "laptop", "car", "copy", "drone", "hint", "ask", "recipes", "news", "title", "pause", "new", "save", "load", "name",
    "display", "sound", "controls", "conflict",
];

/// Aim, at the floor when nothing is within reach that way.
fn aim_somewhere(g: &mut Game) {
    g.aim();
    if g.target.aim.is_none() {
        g.player.pitch = -0.2;
        g.aim();
    }
}

/// Open a named part of the interface. False if unknown.
pub fn apply_interface(g: &mut Game, name: &str) -> bool {
    match name {
        "play" => {}
        "frames" => g.show_frames = true,
        // to the person aimed at, or else to the first on the street
        "talk" => {
            g.aim();
            talk::meet(g, g.target.person.unwrap_or(Who::Passer(0)));
        }
        // the first room stands empty, and Mr Hire has somebody for it
        "errand" => {
            let (ty, dir) = (MachineType::ProductOwner.into(), Some(1));
            g.queue(ActionKind::Place { ty, x: 3, y: 3, dir, model: None, tier: None });
            g.sim.apply_pending();
            g.aim();
            talk::meet(g, g.target.person.unwrap_or(Who::Passer(0)));
        }
        // the round has all that its pitch asks for
        "pitch" => {
            let closed = g.sim.state().milestones_reached.len();
            g.company.ready_made = false;
            let st = g.sim.state_mut();
            st.campaign = true;
            st.tutorial.done = true;
            st.hired = st.hired.max(1);
            st.company.rounds_seen = closed;
            st.sprints.done = SPRINTS.iter().filter(|s| s.round <= closed).map(|s| s.id.to_string()).collect();
            if let Some(next) = MILESTONES.get(closed) {
                st.company.cash = next.price;
                st.stats.products.extend(next.requires_product.map(|p| (p.kind.key().to_string(), 1_000_000)));
                st.unlocked_models.extend(next.requires_model.map(String::from));
            }
            let host = crate::errands::host(closed.min(MILESTONES.len() - 1) as u8).id;
            if let Some(who) = talk::givers().into_iter().find(|&w| talk::character(w).is_some_and(|c| c.id == host)) {
                talk::meet(g, who);
            }
        }
        "hand" => g.hand = Some(EntityType::Machine(MachineType::Office)),
        // a belt from four cells to the right of what the player looks at, and one nearer
        "run" => {
            g.hand = Some(EntityType::Belt);
            aim_somewhere(g);
            g.run_from = g.target.aim.map(|a| Aim { cell: (a.cell.0 + 4, a.cell.1 + 1), at: a.at + Vec2::new(4.0, 1.0) * CELL });
        }
        "build" => {
            g.panel = Some(Panel::Build);
            g.hovered = Some(EntityType::Machine(MachineType::Office));
        }
        // the machine aimed at, or else the first one with posts for people
        "machine" => {
            g.aim();
            let machine = |id: &u32| g.sim.state().machine(*id).is_some();
            let first = || g.sim.state().entities.values().find_map(|e| e.as_machine().filter(|m| building(m.ty).posts.is_some()).map(|m| m.id));
            g.panel = g.target.entity.filter(machine).or_else(first).map(Panel::Machine);
        }
        // the same one, with its people taken off
        "hire" => {
            apply_interface(g, "machine");
            let Some(Panel::Machine(id)) = g.panel else { return true };
            let there: Vec<u32> = posts_view(g.sim.world(), id).iter().flat_map(|p| &p.people).map(|p| p.id).collect();
            for worker in there {
                g.sim.queue(ActionKind::Relieve { worker });
            }
            g.sim.step();
        }
        "research" => g.panel = Some(Panel::Research),
        // a company at Series A, with an order on its way and one to learn from
        "clients" => {
            use autonation_sim::config::NAMED_CLIENTS;
            g.sim.queue(ActionKind::SkipTutorial);
            g.sim.apply_pending();
            let st = g.sim.state_mut();
            st.milestones_reached = vec![1, 2];
            st.stock.earned = 6;
            st.stock.gear = vec!["long-tape".into()];
            for c in NAMED_CLIENTS.iter().take(3) {
                g.sim.queue(ActionKind::TakeOrder { client: c.id.into() });
            }
            g.sim.step();
            let orders = &mut g.sim.state_mut().orders;
            for o in orders.iter_mut().take(2) {
                o.done = true;
            }
            if let Some(first) = orders.first_mut() {
                first.learned = Some(NAMED_CLIENTS[0].recipes[1].1.into());
            }
            g.panel = Some(Panel::Clients);
        }
        // what code is, or the building aimed at
        "glossary" => {
            use autonation_sim::config::Thing;
            g.aim();
            g.reading = crate::glossary::at_hand(g).or(Some(Subject::Thing(Thing::Item(autonation_sim::ItemKind::Code))));
            g.panel = Some(Panel::Glossary);
        }
        "laptop" => g.panel = Some(Panel::Laptop),
        "car" => g.panel = Some(Panel::Car),
        // all that stands there, in the copy machine
        "copy" => {
            let machines = || g.sim.state().entities.values().filter_map(|e| e.as_machine());
            let corner = |pick: fn(i32, i32) -> i32| (machines().map(|m| m.x).reduce(pick), machines().map(|m| m.y).reduce(pick));
            if let ((Some(x), Some(y)), (Some(tx), Some(ty))) = (corner(i32::min), corner(i32::max)) {
                let to = (tx.min(x + 7), ty.min(y + 5));
                g.copier = copy_from(g.sim.world(), (x, y), to).ok().map(Copier::Holding);
            }
            match g.view {
                View::Walk => aim_somewhere(g),
                View::Overhead => g.aim_from_above(gear::ray(g, Vec2::new(0.35, 0.1), 1.6)),
            }
        }
        // a building in the hands of the drone
        "drone" => {
            g.hand = Some(EntityType::Machine(MachineType::Office));
            g.aim_from_above(gear::ray(g, Vec2::new(0.1, -0.35), 1.6));
        }
        // the power has been gone for half a minute
        "hint" => {
            in_round(g, 3);
            let generators: Vec<(i32, i32)> = g.sim.state().entities.values().filter_map(|e| e.as_machine()).filter(|m| m.ty == MachineType::Generator).map(|m| (m.x, m.y)).collect();
            for (x, y) in generators {
                g.sim.queue(ActionKind::Remove { x, y, layer: None });
            }
            g.sim.run(30 * TICKS_PER_SECOND);
            g.said = None;
        }
        // somebody asked Aurora, and asked again
        "ask" => {
            g.frame(&crate::Input { dt: 0.3, ..crate::Input::default() }, &mut crate::saves::Memory::default());
            guidance::ask(g);
            guidance::ask(g);
        }
        // a build room of a company at Seed, with recipes still to come
        "recipes" => {
            in_round(g, 1);
            let room = g.sim.state().entities.values().filter_map(|e| e.as_machine()).find(|m| m.ty == MachineType::ProductStudio).map(|m| m.id);
            g.panel = room.map(Panel::Machine);
        }
        // the card about the recipes that a sprint has just opened
        "news" => {
            in_round(g, 3);
            g.sim.state_mut().tutorial.tips_seen.retain(|t| !t.starts_with("recipes:"));
        }
        "title" => g.menu = Some(Menu::new(Home::Title)),
        "pause" => g.pause_at(None),
        "new" => g.pause_at(Some(Page::New)),
        "save" => g.pause_at(Some(Page::Save)),
        "load" => g.pause_at(Some(Page::Load)),
        "name" => g.pause_at(Some(Page::Name(1))),
        "display" => g.pause_at(Some(Page::Settings(Tab::Display))),
        "sound" => g.pause_at(Some(Page::Settings(Tab::Sound))),
        "controls" => g.pause_at(Some(Page::Settings(Tab::Controls))),
        // a key with two jobs
        "conflict" => {
            g.settings.keys.set(Bind::Dismantle, Some(Bind::Rotate.usual()));
            g.pause_at(Some(Page::Settings(Tab::Controls)));
        }
        _ => return false,
    }
    true
}

/// The scenario as a game of a company that has closed so many rounds, with what it has so far explained.
fn in_round(g: &mut Game, closed: usize) {
    g.said = None;
    let st = g.sim.state_mut();
    st.campaign = true;
    st.milestones_reached = MILESTONES.iter().take(closed).map(|m| m.index).collect();
    st.company.rounds_seen = closed;
    st.company.cash = 250_000.0;
    let areas = AREAS.iter().map(|a| format!("way:{}", a.id));
    let products = PRODUCTS.iter().map(|p| format!("product:{}", p.kind.key()));
    let recipes = SPRINTS.iter().map(|s| format!("recipes:{}", s.id));
    st.tutorial.tips_seen.extend(areas.chain(products).chain(recipes));
}

/// A game set up from the options: started, warmed up and, for a screenshot, frozen in place.
pub fn start(params: &Params) -> Game {
    if params.title {
        return Game::title();
    }
    let mut g = Game::new(params.start);
    let events = g.sim.run(params.warmup);
    // what stands there now decides where the player stands
    let company = std::mem::take(&mut g.company);
    g = Game::with_sim(g.sim);
    g.company = company;
    if let Some(view) = &params.capture {
        apply_viewpoint(&mut g, view);
        g.frozen = true;
    }
    if let Some(ui) = &params.ui {
        g.record(events);
        apply_interface(&mut g, ui);
    }
    g
}
