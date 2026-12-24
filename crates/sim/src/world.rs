//! The simulation's shared working context: the saved game state plus everything derived from it
//! (layout, networks) and the events of the current step. The stage and action modules all work on
//! a World; `Sim` is the public face that owns one.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::config::{NARRATOR_VOICES, Narration, Unit, building, model_order};
use crate::entities::{needs_compute, needs_power, work};
use crate::jobs::in_a_shop;
use crate::layout::{Layout, build_layout};
use crate::stages::networks::{stage_networks, training_network_index};
use crate::types::{Entity, GameState, Item, ItemKind, Layer, LineType, MachineEntity};
use crate::staff::staff_speed;
use crate::upgrades::upgrade_speed;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EventLevel {
    Info,
    Warn,
    Success,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimEvent {
    pub tick: u64,
    pub level: EventLevel,
    pub text: String,
    /// set when the narrator says it: the name of its current voice
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker: Option<String>,
}

#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkInfo {
    pub kind: LineType,
    pub index: usize,
    pub supply: f64,
    pub demand: f64,
    pub capacity: f64,
    pub ratio: f64,
    /// machine ids attached to this network
    pub machines: Vec<u32>,
}

/// In / out, for flow counters.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FlowDir {
    In,
    Out,
}

pub struct World {
    pub state: GameState,
    cached: Option<Arc<Layout>>,
    /// network supply ratios for this tick, set by stage 2 (index = LineType as usize)
    pub nets: [Vec<NetworkInfo>; 2],
    pub events: Vec<SimEvent>,
}

impl World {
    pub fn new(state: GameState) -> World {
        World {
            state,
            cached: None,
            nets: [vec![], vec![]],
            events: vec![],
        }
    }

    pub fn layout(&mut self) -> Arc<Layout> {
        if self.cached.is_none() {
            self.cached = Some(Arc::new(build_layout(&self.state)));
        }
        self.cached.clone().unwrap()
    }

    /// Call after any change to what is where; the layout and networks are rebuilt on next use.
    pub fn invalidate(&mut self) {
        self.cached = None;
        self.nets = [vec![], vec![]];
    }

    pub fn emit(&mut self, level: EventLevel, text: impl Into<String>) {
        self.events.push(SimEvent {
            tick: self.state.tick,
            level,
            text: text.into(),
            speaker: None,
        });
    }

    pub fn warn(&mut self, text: impl Into<String>) {
        self.emit(EventLevel::Warn, text);
    }

    /// The narrator says a line, in the voice it was written in.
    pub fn narrate(&mut self, n: Narration, level: EventLevel) {
        self.narrate_text(n.voice, n.text, level);
    }

    pub fn narrate_text(&mut self, voice: usize, text: &str, level: EventLevel) {
        self.events.push(SimEvent {
            tick: self.state.tick,
            level,
            text: text.to_string(),
            speaker: NARRATOR_VOICES.get(voice).map(|s| s.to_string()),
        });
    }

    pub fn cell(&self, x: i32, y: i32) -> usize {
        (y * self.state.width + x) as usize
    }

    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.state.width && y < self.state.height
    }

    /// The id of what is on (x, y) in `layer`, if anything.
    pub fn id_at(&mut self, x: i32, y: i32, layer: Layer) -> Option<u32> {
        if !self.in_bounds(x, y) {
            return None;
        }
        let id = self.layout().at(layer, x, y);
        (id != 0).then_some(id)
    }

    pub fn entity_at(&mut self, x: i32, y: i32, layer: Layer) -> Option<&Entity> {
        let id = self.id_at(x, y, layer)?;
        self.state.entities.get(&id)
    }

    pub fn networks(&mut self, kind: LineType) -> &[NetworkInfo] {
        let layout = self.layout();
        if self.nets[kind as usize].is_empty() && !layout.networks[kind as usize].is_empty() {
            stage_networks(self, &layout);
        }
        &self.nets[kind as usize]
    }

    pub fn network_index_of(&mut self, machine_id: u32, kind: LineType) -> Option<usize> {
        self.layout().net_of_machine[kind as usize]
            .get(&machine_id)
            .copied()
    }

    pub fn network_of(&mut self, machine_id: u32, kind: LineType) -> Option<NetworkInfo> {
        let idx = self.network_index_of(machine_id, kind)?;
        self.networks(kind).get(idx).cloned()
    }

    pub fn ratio_of(&mut self, machine_id: u32, kind: LineType) -> Option<f64> {
        let idx = self.network_index_of(machine_id, kind)?;
        self.networks(kind).get(idx).map(|n| n.ratio)
    }

    /// The compute network identified by a compute-line cell or a server cell.
    pub fn compute_network_at(&mut self, x: i32, y: i32) -> Option<NetworkInfo> {
        if !self.in_bounds(x, y) || in_a_shop(&self.state, x, y) {
            return None; // nobody trains a model on a client's router
        }
        let layout = self.layout();
        let idx = layout.net_of_cell[LineType::ComputeLine as usize][layout.cell(x, y)];
        if idx >= 0 {
            return self
                .networks(LineType::ComputeLine)
                .get(idx as usize)
                .cloned();
        }
        let id = self.id_at(x, y, Layer::Building)?;
        let m = self.state.machine(id)?;
        if building(m.ty).supplies.map(|s| s.unit) == Some(Unit::TokS) {
            return self.network_of(id, LineType::ComputeLine);
        }
        None
    }

    /// The compute network the training run draws on, or -1.
    pub fn training_network(&mut self) -> i32 {
        let layout = self.layout();
        training_network_index(self, &layout)
    }

    /// Speed multiplier: the lowest supply ratio (0..1) among the networks the machine needs,
    /// times what bought upgrades add for its type, what a manager nearby gets out of it, and how fast its people are.
    pub fn speed_of(&mut self, id: u32) -> f64 {
        let Some(ty) = self.state.machine(id).map(|m| m.ty) else {
            return 1.0;
        };
        let staff = staff_speed(self.state.machine(id).unwrap());
        self.fed(id) * upgrade_speed(&self.state, ty) * self.management(id) * staff
    }

    /// The share it gets of the power and compute it asks for (the lower of the two).
    pub fn fed(&mut self, id: u32) -> f64 {
        let Some(def) = self.state.machine(id).map(work) else {
            return 1.0;
        };
        let mut speed: f64 = 1.0;
        if needs_power(def) {
            speed = speed.min(self.ratio_of(id, LineType::PowerLine).unwrap_or(0.0));
        }
        if needs_compute(def) {
            speed = speed.min(self.ratio_of(id, LineType::ComputeLine).unwrap_or(0.0));
        }
        speed
    }

    /// How much faster the managers around an agent make it (1 = nobody manages it). Two managers don't
    /// add up: the better one counts. A manager short of power or compute manages less.
    pub fn management(&mut self, id: u32) -> f64 {
        let layout = self.layout();
        let mut best: f64 = 1.0;
        for &boss in layout.managers.get(&id).map(Vec::as_slice).unwrap_or(&[]) {
            let Some(manages) = self.state.machine(boss).and_then(|m| building(m.ty).manages) else { continue };
            best = best.max(1.0 + manages.boost * self.speed_of(boss));
        }
        best
    }

    pub fn is_machine(e: Option<&Entity>) -> bool {
        matches!(e, Some(Entity::Machine(_)))
    }

    pub fn newest_model(&self) -> String {
        let mut models = self.state.unlocked_models.clone();
        // Stable sort, newest first, as the TypeScript sim did.
        models.sort_by_key(|m| std::cmp::Reverse(model_order(m)));
        models
            .into_iter()
            .next()
            .unwrap_or_else(|| "1.0".to_string())
    }

    /// Count an item into or out of a machine, for throughput rates.
    pub fn count(m: &mut MachineEntity, dir: FlowDir, key: &str, n: u64) {
        let flow = m.flow.get_or_insert_with(Default::default);
        let map = match dir {
            FlowDir::In => &mut flow.inp,
            FlowDir::Out => &mut flow.out,
        };
        *map.entry(key.to_string()).or_insert(0) += n;
    }

    /// Work on one machine with the rest of the world at hand. The machine is out of the entity map
    /// while `f` runs, so `f` must not look it up by id or change the layout.
    pub fn with_machine<R>(
        &mut self,
        id: u32,
        f: impl FnOnce(&mut World, &mut MachineEntity) -> R,
    ) -> Option<R> {
        let mut e = self.state.entities.remove(&id)?;
        let r = match &mut e {
            Entity::Machine(m) => Some(f(self, m)),
            _ => None,
        };
        self.state.entities.insert(id, e);
        r
    }

    pub fn new_item(&mut self, kind: ItemKind) -> Item {
        *self
            .state
            .stats
            .produced
            .entry(kind.key().to_string())
            .or_insert(0) += 1;
        let id = self.state.next_id;
        self.state.next_id += 1;
        Item::new(id, kind)
    }
}
