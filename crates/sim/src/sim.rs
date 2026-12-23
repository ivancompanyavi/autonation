//! The public face of the simulation. Game rules live in the modules it calls: `actions`, `moves`
//! and `undo` for player actions, `stages` for the tick.

use indexmap::IndexMap;
use serde::Serialize;
use serde_json::{Value, json};

use crate::actions::{apply_action, can_place};
use crate::company::new_company;
use crate::areas::move_to_campus;
use crate::config::{CAMPUS_HEIGHT, CAMPUS_WIDTH, CASH, MAP_HEIGHT, MAP_WIDTH, MILESTONES, ModelId, RESEARCH, STARTING_MODELS};
use crate::moves::{can_move, entities_in_rect};
use crate::stages::{
    belts::stage_belts, consumption::stage_consumption, generation::stage_generation,
    machines::stage_machines, networks::stage_networks,
};
use crate::tutorial::{finished_tutorial, new_tutorial, unlocked_types};
use crate::types::{
    Action, ActionKind, CompanyState, Entity, EntityType, GameState, History, ItemKind, Layer, LineType,
    MachineType, RoundStart, Stats,
};
use crate::undo::{UndoHistory, undoable};
use crate::upgrades::{ProductProgress, pitch_product};
use crate::world::{EventLevel, NetworkInfo, SimEvent, World};

pub fn create_state(seed: u32, width: i32, height: i32) -> GameState {
    let mut state = GameState {
        version: 1,
        tick: 0,
        width,
        height,
        rng: seed,
        next_id: 1,
        entities: Default::default(),
        pending: vec![],
        unlocked_models: STARTING_MODELS.iter().map(|s| s.to_string()).collect(),
        completed_research: vec![],
        training: None,
        milestones_reached: vec![],
        upgrades: vec![],
        blueprints: IndexMap::new(),
        tutorial: finished_tutorial(),
        campaign: false,
        campus: false,
        jobs: vec![],
        stats: Stats::default(),
        company: placeholder_company(),
    };
    state.company = new_company(&state);
    state
}

fn placeholder_company() -> CompanyState {
    CompanyState {
        valuation: 0.0,
        cash: 0.0,
        shipped_valued: 0,
        rounds_seen: 0,
        models_seen: 0,
        energy: 0.0,
        history: History {
            start: 0,
            every: 1,
            shipped: vec![],
            valuation: vec![],
        },
        round_start: RoundStart {
            tick: 0,
            shipped: 0,
            products: IndexMap::new(),
            energy: 0.0,
            code: 0,
            defective: 0,
        },
        benchmarks: vec![],
        leaderboard: None,
    }
}

/// Options for a new game.
#[derive(Clone, Copy, Debug, Default)]
pub struct CreateOptions {
    /// start with onboarding: only the first step's buildings are unlocked
    pub tutorial: bool,
    /// buildings unlock round by round (a tutorial game is always a campaign)
    pub campaign: bool,
    /// played on the campus, area by area; otherwise on one open map (`areas`)
    pub campus: bool,
}

/// The pitch of the next funding round to close.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MilestoneProgress {
    pub index: u32,
    pub round: &'static str,
    pub name: &'static str,
    pub price: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requires_model: Option<&'static str>,
    pub model_ready: bool,
    /// products it still wants shipped (campaign games)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub product: Option<ProductProgress>,
}

/// What a move would do, without doing it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MovePreview {
    pub ok: bool,
    pub added: Vec<Entity>,
    pub failed: bool,
}

pub struct Sim {
    w: World,
    history: UndoHistory,
}

impl Sim {
    pub fn new(state: GameState) -> Sim {
        Sim {
            w: World::new(state),
            history: UndoHistory::default(),
        }
    }

    /// A new game. Without options it is a sandbox: everything is buildable.
    pub fn create(seed: u32, opts: CreateOptions) -> Sim {
        let (width, height) = if opts.campus { (CAMPUS_WIDTH, CAMPUS_HEIGHT) } else { (MAP_WIDTH, MAP_HEIGHT) };
        let mut state = create_state(seed, width, height);
        state.campus = opts.campus;
        if opts.tutorial {
            state.tutorial = new_tutorial();
        }
        if opts.tutorial || opts.campaign {
            state.campaign = true;
        }
        Sim::new(state)
    }

    pub fn state(&self) -> &GameState {
        &self.w.state
    }

    /// Direct access to the state, for tests and tools. Call `invalidate` after moving things.
    pub fn state_mut(&mut self) -> &mut GameState {
        &mut self.w.state
    }

    /// Forget derived data (layout, networks) after the state was edited from outside.
    pub fn invalidate(&mut self) {
        self.w.invalidate();
    }

    /// Replace the whole state (e.g. after a UI edited a copy). Keeps the undo history.
    pub fn set_state(&mut self, state: GameState) {
        self.w.state = state;
        self.w.invalidate();
    }

    pub fn serialize(&self) -> String {
        serde_json::to_string(&self.w.state).expect("the state is plain JSON")
    }

    /// Load a save, upgrading saves from older builds.
    pub fn deserialize(json: &str) -> Result<Sim, String> {
        let mut v: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let obj = v.as_object_mut().ok_or("a save is a JSON object")?;
        // saves from before the tutorial
        if !obj.contains_key("tutorial") {
            obj.insert(
                "tutorial".into(),
                serde_json::to_value(finished_tutorial()).unwrap(),
            );
        }
        // saves from before cash
        if let Some(c) = obj.get_mut("company").and_then(Value::as_object_mut) {
            c.entry("cash").or_insert(Value::from(CASH.start));
        }
        let had_company = obj.contains_key("company");
        if !had_company {
            obj.insert(
                "company".into(),
                serde_json::to_value(placeholder_company()).unwrap(),
            );
        }
        count_products(obj);
        drop_retired_buildings(obj);
        // a save made with the game paused may hold an action this build no longer has
        if let Some(pending) = obj.get_mut("pending").and_then(Value::as_array_mut) {
            pending.retain(|a| a.get("kind").and_then(Value::as_str) != Some("rehire"));
        }
        let mut state: GameState = serde_json::from_value(v).map_err(|e| e.to_string())?;
        if !had_company {
            state.company = new_company(&state); // saves from before valuation and growth
        }
        Ok(Sim::new(state))
    }

    /// Load a save to play on the campus, moving saves from before it there (`areas::move_to_campus`).
    /// Also returns how many things had no room there and were refunded.
    pub fn deserialize_on_campus(json: &str) -> Result<(Sim, usize), String> {
        let mut sim = Sim::deserialize(json)?;
        let homeless = move_to_campus(&mut sim.w);
        Ok((sim, homeless))
    }

    // ---------------------------------------------------------------- time

    /// Queue a player action; it is applied at the start of the next tick.
    pub fn queue(&mut self, action: impl Into<Action>) {
        self.w.state.pending.push(action.into());
    }

    /// Apply queued actions immediately without advancing time (used for setting up layouts).
    pub fn apply_pending(&mut self) -> Vec<SimEvent> {
        self.w.events.clear();
        self.apply_actions();
        std::mem::take(&mut self.w.events)
    }

    pub fn run(&mut self, ticks: u32) -> Vec<SimEvent> {
        let mut all = vec![];
        for _ in 0..ticks {
            all.extend(self.step());
        }
        all
    }

    /// Advance one tick. The stage order is part of the contract (Technical spec): don't reorder it.
    pub fn step(&mut self) -> Vec<SimEvent> {
        self.w.events.clear();
        self.apply_actions();
        let w = &mut self.w;
        let layout = w.layout();
        stage_generation(w, &layout);
        stage_networks(w, &layout);
        stage_belts(w, &layout);
        stage_machines(w, &layout);
        stage_consumption(w);
        w.state.tick += 1;
        std::mem::take(&mut w.events)
    }

    fn apply_actions(&mut self) {
        let actions = std::mem::take(&mut self.w.state.pending);
        for a in &actions {
            if a.kind == ActionKind::Undo {
                self.history.undo(&mut self.w);
            } else if undoable(&a.kind) {
                self.history.record(&mut self.w, a, |w| apply_action(w, a));
            } else {
                apply_action(&mut self.w, a);
            }
        }
    }

    // ---------------------------------------------------------------- read-only queries

    pub fn entity(&self, id: u32) -> Option<&Entity> {
        self.w.state.entities.get(&id)
    }

    pub fn entity_at(&mut self, x: i32, y: i32, layer: Layer) -> Option<&Entity> {
        self.w.entity_at(x, y, layer)
    }

    pub fn networks(&mut self, kind: LineType) -> Vec<NetworkInfo> {
        self.w.networks(kind).to_vec()
    }

    pub fn network_of(&mut self, machine_id: u32, kind: LineType) -> Option<NetworkInfo> {
        self.w.network_of(machine_id, kind)
    }

    /// The network of the power or compute line on cell (x, y), if there is one.
    pub fn line_network_at(&mut self, x: i32, y: i32, kind: LineType) -> Option<NetworkInfo> {
        if !self.w.in_bounds(x, y) {
            return None;
        }
        let layout = self.w.layout();
        let idx = layout.net_of_cell[kind as usize][layout.cell(x, y)];
        if idx < 0 {
            return None;
        }
        self.w.networks(kind).get(idx as usize).cloned()
    }

    /// The compute network identified by a compute-line cell or a server cell.
    pub fn compute_network_at(&mut self, x: i32, y: i32) -> Option<NetworkInfo> {
        self.w.compute_network_at(x, y)
    }

    /// Current speed multiplier (0..1) of a machine: the lowest ratio among the networks it needs.
    pub fn machine_speed(&mut self, id: u32) -> f64 {
        if self.w.state.machine(id).is_none() {
            return 1.0;
        }
        self.w.speed_of(id)
    }

    /// Whether `ty` fits with its top-left cell at (x, y): inside the map and on free cells of its layer.
    pub fn can_place(&mut self, ty: EntityType, x: i32, y: i32) -> Result<(), &'static str> {
        can_place(&mut self.w, ty, x, y)
    }

    pub fn entities_in_rect(&self, x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<u32> {
        entities_in_rect(&self.w, x0, y0, x1, y1)
    }

    pub fn can_move(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, dx: i32, dy: i32) -> bool {
        can_move(&mut self.w, x0, y0, x1, y1, dx, dy)
    }

    /// Dry-run a move on a copy of the state: whether it is allowed, and the belts and lines
    /// auto-reconnect would lay. Used for the move preview; never touches this sim.
    pub fn preview_move(
        &mut self,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        dx: i32,
        dy: i32,
    ) -> MovePreview {
        if !self.can_move(x0, y0, x1, y1, dx, dy) {
            return MovePreview {
                ok: false,
                added: vec![],
                failed: false,
            };
        }
        let mut state = self.w.state.clone();
        state.pending.clear();
        let mut copy = Sim::new(state);
        copy.queue(ActionKind::Move {
            x0,
            y0,
            x1,
            y1,
            dx,
            dy,
            reconnect: None,
        });
        let events = copy.apply_pending();
        let first_new = self.w.state.next_id;
        let added = copy
            .w
            .state
            .entities
            .values()
            .filter(|e| e.id() >= first_new)
            .cloned()
            .collect();
        MovePreview {
            ok: true,
            added,
            failed: events.iter().any(|e| e.level == EventLevel::Warn),
        }
    }

    /// Steps that an `undo` action can revert right now.
    pub fn undo_depth(&self) -> usize {
        self.history.depth()
    }

    /// Building and line types the player may place right now.
    pub fn buildable_types(&self) -> Vec<EntityType> {
        unlocked_types(&self.w.state)
    }

    pub fn models_unlocked(&self) -> Vec<ModelId> {
        self.w.state.unlocked_models.clone()
    }

    pub fn newest_model(&self) -> ModelId {
        self.w.newest_model()
    }

    /// The pitch of the next funding round to close, or None when every round is closed.
    pub fn milestone_progress(&self) -> Option<MilestoneProgress> {
        let st = &self.w.state;
        let next = MILESTONES.iter().find(|m| !st.milestone_reached(m.index))?;
        Some(MilestoneProgress {
            index: next.index,
            round: next.round,
            name: next.name,
            price: next.price,
            requires_model: next.requires_model,
            model_ready: next.requires_model.is_none_or(|m| st.model_unlocked(m)),
            product: pitch_product(st, next),
        })
    }

    pub fn available_research(&self) -> Vec<String> {
        let st = &self.w.state;
        RESEARCH
            .iter()
            .filter(|r| {
                !st.completed_research.iter().any(|c| c == r.id)
                    && st.milestone_reached(r.requires_milestone)
                    // after the IPO they come one at a time, and only where there is room for them (not in the 2D game)
                    && r.after.is_none_or(|m| st.campus && st.model_unlocked(m))
            })
            .map(|r| r.id.to_string())
            .collect()
    }

    pub fn is_complete(&self) -> bool {
        MILESTONES
            .iter()
            .all(|m| self.w.state.milestone_reached(m.index))
    }

    /// The working context, for the read-only views.
    pub fn world(&mut self) -> &mut World {
        &mut self.w
    }
}

/// Saves from before there were several products: everything they shipped was a feature.
fn count_products(obj: &mut serde_json::Map<String, Value>) {
    for path in ["stats", "company"] {
        let Some(mut counters) = obj.get_mut(path) else {
            continue;
        };
        if path == "company" {
            let Some(start) = counters.get_mut("roundStart") else {
                continue;
            };
            counters = start;
        }
        if let Some(c) = counters.as_object_mut() {
            let features = c.get("shipped").and_then(Value::as_u64).unwrap_or(0);
            c.entry("products")
                .or_insert_with(|| json!({ ItemKind::Feature.key(): features }));
        }
    }
}

/// Old saves may hold buildings this build no longer has (the consultancy, ticket board and
/// developer desk made way for universities, product owners and offices), and items of kinds it
/// no longer has. Drop them, so the save still loads.
fn drop_retired_buildings(obj: &mut serde_json::Map<String, Value>) {
    let Some(entities) = obj.get_mut("entities").and_then(Value::as_object_mut) else {
        return;
    };
    entities.retain(|_, e| {
        let ty = e.get("type").and_then(Value::as_str).unwrap_or("");
        ty == "belt"
            || ty == "powerLine"
            || ty == "computeLine"
            || MachineType::from_key(ty).is_some()
    });
    for e in entities.values_mut() {
        if e.get("type").and_then(Value::as_str) == Some("belt") {
            if let Some(kind) = e.pointer_mut("/item/kind") {
                if kind.as_str() == Some("ticket") {
                    *kind = Value::from("story");
                }
            }
        }
    }
}
