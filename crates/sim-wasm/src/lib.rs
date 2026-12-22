//! WebAssembly bindings of the sim for the 2D game. Everything crosses as JSON strings: the
//! TypeScript package `@autonation/sim` wraps these in its typed API.

mod dispatch;

use autonation_sim::rates::FlowRates;
use autonation_sim::{CreateOptions, Sim};
use wasm_bindgen::prelude::*;

pub use dispatch::{call_sim, call_static, scenario};

fn err(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

/// One game.
#[wasm_bindgen]
pub struct WasmSim {
    sim: Sim,
}

#[wasm_bindgen]
impl WasmSim {
    /// A new game (see `Sim::create`).
    pub fn create(seed: u32, tutorial: bool, campaign: bool) -> WasmSim {
        WasmSim { sim: Sim::create(seed, CreateOptions { tutorial, campaign, campus: false }) }
    }

    /// A game from a state as is (no save migration).
    #[wasm_bindgen(js_name = fromState)]
    pub fn from_state(json: &str) -> Result<WasmSim, JsError> {
        let state = dispatch::parse_state(json).map_err(err)?;
        Ok(WasmSim { sim: Sim::new(state) })
    }

    /// Load a save, upgrading saves from older builds.
    pub fn deserialize(json: &str) -> Result<WasmSim, JsError> {
        Ok(WasmSim { sim: Sim::deserialize(json).map_err(err)? })
    }

    /// A sample line from `scenarios` (`basicLine`, `garageLine`, `seriesALine`, `bigFactory`).
    pub fn scenario(name: &str, opts: &str) -> Result<WasmSim, JsError> {
        Ok(WasmSim { sim: scenario(name, opts).map_err(err)? })
    }

    pub fn state(&self) -> String {
        self.sim.serialize()
    }

    /// Replace the state (keeps the undo history), e.g. after a test edited it.
    #[wasm_bindgen(js_name = setState)]
    pub fn set_state(&mut self, json: &str) -> Result<(), JsError> {
        let state = dispatch::parse_state(json).map_err(err)?;
        self.sim.set_state(state);
        Ok(())
    }

    pub fn tick(&self) -> f64 {
        self.sim.state().tick as f64
    }

    pub fn queue(&mut self, action: &str) -> Result<(), JsError> {
        let a: autonation_sim::Action = serde_json::from_str(action).map_err(err)?;
        self.sim.queue(a);
        Ok(())
    }

    #[wasm_bindgen(js_name = applyPending)]
    pub fn apply_pending(&mut self) -> String {
        serde_json::to_string(&self.sim.apply_pending()).unwrap()
    }

    pub fn step(&mut self) -> String {
        serde_json::to_string(&self.sim.step()).unwrap()
    }

    pub fn run(&mut self, ticks: u32) -> String {
        serde_json::to_string(&self.sim.run(ticks)).unwrap()
    }

    /// A query or view of this game: `name` and a JSON array of arguments, JSON back.
    pub fn call(&mut self, name: &str, args: &str) -> Result<String, JsError> {
        call_sim(&mut self.sim, name, args).map_err(err)
    }
}

/// A query that needs no game: `name` and a JSON array of arguments, JSON back.
#[wasm_bindgen(js_name = callStatic)]
pub fn call_static_js(name: &str, args: &str) -> Result<String, JsError> {
    call_static(name, args).map_err(err)
}

/// Every config table, as JSON.
#[wasm_bindgen]
pub fn config() -> String {
    autonation_sim::export::config_export().to_string()
}

/// Rolling per-minute throughput averages (see `rates::FlowRates`).
#[wasm_bindgen]
pub struct WasmFlowRates {
    rates: FlowRates,
}

#[wasm_bindgen]
impl WasmFlowRates {
    #[wasm_bindgen(constructor)]
    pub fn new(window_ticks: f64, sample_every: f64) -> WasmFlowRates {
        WasmFlowRates { rates: FlowRates::new(window_ticks as u64, sample_every as u64) }
    }

    pub fn reset(&mut self) {
        self.rates.reset();
    }

    pub fn sample(&mut self, sim: &WasmSim) {
        self.rates.sample(sim.sim.state());
    }

    pub fn rates(&self, id: u32) -> String {
        serde_json::to_string(&self.rates.rates(id)).unwrap()
    }
}
