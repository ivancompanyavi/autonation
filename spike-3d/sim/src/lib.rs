//! Autonation 3D spike: the simulation. Pure Rust, no engine, no clock, no browser.
//! Clients change the world only through `Sim::queue` and read it only through views.

pub mod actions;
pub mod config;
pub mod inspect;
pub mod layout;
pub mod rng;
pub mod scenarios;
mod step;
pub mod types;

pub use actions::PlaceError;
pub use inspect::{Inspection, ItemView, Mood};
pub use types::*;

use layout::Layout;

pub struct Sim {
    state: State,
    layout: Layout,
    queue: Vec<Action>,
}

impl Sim {
    pub fn new(state: State) -> Sim {
        let layout = Layout::build(&state);
        Sim { state, layout, queue: Vec::new() }
    }

    pub fn scenario(name: &str, seed: u64) -> Option<Sim> {
        scenarios::by_name(name, seed).map(Sim::new)
    }

    /// Queue an action; it applies at the start of the next step.
    pub fn queue(&mut self, action: Action) {
        self.queue.push(action);
    }

    pub fn step(&mut self) {
        for action in std::mem::take(&mut self.queue) {
            if actions::apply(&mut self.state, &self.layout, action) {
                self.layout = Layout::build(&self.state);
            }
        }
        step::belts(&mut self.state, &self.layout);
        step::machine_outputs(&mut self.state, &self.layout);
        step::machines(&mut self.state);
        self.state.tick += 1;
    }

    pub fn run(&mut self, ticks: u64) {
        for _ in 0..ticks {
            self.step();
        }
    }

    // ---- read-only views ----

    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn stats(&self) -> &Stats {
        &self.state.stats
    }

    pub fn entity_at(&self, x: i32, z: i32) -> Option<&Entity> {
        self.layout.at(x, z).map(|i| &self.state.entities[i])
    }

    pub fn can_place(&self, kind: Kind, x: i32, z: i32) -> Result<(), PlaceError> {
        actions::can_place(&self.layout, kind, x, z)
    }

    pub fn items(&self, alpha: f32) -> Vec<ItemView> {
        inspect::items(&self.state, alpha)
    }

    pub fn solid_height(&self, x: i32, z: i32) -> Option<f32> {
        inspect::solid_height(&self.state, &self.layout, x, z)
    }

    pub fn inspect_at(&self, x: i32, z: i32) -> Option<Inspection> {
        self.entity_at(x, z).map(inspect::inspect)
    }
}
