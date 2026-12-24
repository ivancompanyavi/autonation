//! Throughput views: rolling per-minute averages of what machines took in and put out, what they
//! could do at best, and the slowest link on the way to the shipping dock.

use std::collections::{HashMap, VecDeque};

use indexmap::IndexMap;
use serde::Serialize;

use crate::config::{
    AgentRole, BELT_TIERS, BuildingDef, TICKS_PER_MINUTE, TICKS_PER_SECOND, BUGS, building, get_model,
};
use crate::entities::{
    cycle_ticks, needs_compute, needs_power, slot_per_cycle, slots_of, team_size, work,
};
use crate::inspect::known_recipes;
use crate::recipes::recipe_of;
use crate::types::{BlueprintSource, Entity, GameState, ItemKind, LineType, MachineEntity, MachineType};
use crate::world::World;

/// Items per minute, by flow key.
pub type PerMinute = IndexMap<String, f64>;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Rates {
    #[serde(rename = "in")]
    pub inp: PerMinute,
    pub out: PerMinute,
    /// game seconds the average covers (less than the window early on)
    pub seconds: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MaxRates {
    #[serde(rename = "in")]
    pub inp: PerMinute,
    pub out: PerMinute,
}

type Counts = (IndexMap<String, u64>, IndexMap<String, u64>);

struct Snapshot {
    tick: u64,
    counts: HashMap<u32, Counts>,
}

fn counts_of(e: &Entity) -> Option<Counts> {
    match e {
        Entity::Belt(b) => Some((
            IndexMap::new(),
            IndexMap::from([("item".to_string(), b.passed.unwrap_or(0))]),
        )),
        Entity::Line(_) => None,
        Entity::Machine(m) => Some(
            m.flow
                .as_ref()
                .map(|f| (f.inp.clone(), f.out.clone()))
                .unwrap_or_default(),
        ),
    }
}

/// Rolling averages of each machine's input and output, in items per minute. Samples the sim's
/// cumulative counters; lives outside the game state, so it never affects determinism or saves.
pub struct FlowRates {
    pub window_ticks: u64,
    pub sample_every: u64,
    snaps: VecDeque<Snapshot>,
}

impl Default for FlowRates {
    fn default() -> Self {
        FlowRates::new(TICKS_PER_MINUTE as u64, TICKS_PER_SECOND as u64)
    }
}

impl FlowRates {
    pub fn new(window_ticks: u64, sample_every: u64) -> FlowRates {
        FlowRates {
            window_ticks,
            sample_every,
            snaps: VecDeque::new(),
        }
    }

    /// Forget every snapshot (e.g. when a different game is loaded).
    pub fn reset(&mut self) {
        self.snaps.clear();
    }

    /// Call after every tick. Snapshots are taken on whole seconds of game time, so a rate always
    /// compares two snapshots exactly `window_ticks` apart.
    pub fn sample(&mut self, state: &GameState) {
        let tick = state.tick;
        if tick < self.snaps.back().map_or(0, |s| s.tick) {
            self.snaps.clear();
        }
        if tick % self.sample_every != 0 {
            return;
        }
        if self.snaps.back().is_some_and(|s| s.tick == tick) {
            return;
        }
        let counts = state
            .entities
            .values()
            .filter_map(|e| counts_of(e).map(|c| (e.id(), c)))
            .collect();
        self.snaps.push_back(Snapshot { tick, counts });
        while self.snaps.len() > 1 && tick - self.snaps[0].tick > self.window_ticks {
            self.snaps.pop_front();
        }
    }

    /// Average rates over the last full window (or all history so far), or None without enough of it.
    pub fn rates(&self, id: u32) -> Option<Rates> {
        let latest = self.snaps.back()?;
        let now = latest.counts.get(&id)?;
        // The snapshot one window back, or the oldest one that already knew this entity.
        let base = self.snaps.iter().find(|s| s.counts.contains_key(&id))?;
        let dt = latest.tick as f64 - base.tick as f64;
        if dt <= 0.0 {
            return None;
        }
        let then = &base.counts[&id];
        let per_min = |a: &IndexMap<String, u64>, b: &IndexMap<String, u64>| {
            let mut out = PerMinute::new();
            for k in a.keys().chain(b.keys()) {
                if out.contains_key(k) {
                    continue;
                }
                let d = *a.get(k).unwrap_or(&0) as f64 - *b.get(k).unwrap_or(&0) as f64;
                out.insert(k.clone(), (d * TICKS_PER_MINUTE as f64) / dt);
            }
            out
        };
        Some(Rates {
            inp: per_min(&now.0, &then.0),
            out: per_min(&now.1, &then.1),
            seconds: dt / TICKS_PER_SECOND as f64,
        })
    }
}

fn per(cycle: f64, n: f64) -> f64 {
    (n * TICKS_PER_MINUTE as f64) / cycle
}

/// Rates at full speed with inputs never short: what a machine can do at best, per minute. Where people work,
/// with one intermediate in it, whose speed is 1.
pub fn max_rates(e: &Entity, src: BlueprintSource) -> Option<MaxRates> {
    match e {
        Entity::Belt(b) => Some(MaxRates {
            inp: PerMinute::new(),
            out: PerMinute::from([(
                "item".to_string(),
                per(BELT_TIERS[b.tier].ticks_per_cell.unwrap() as f64, 1.0),
            )]),
        }),
        Entity::Line(_) => None,
        Entity::Machine(m) => machine_max_rates(m, src),
    }
}

pub fn machine_max_rates(m: &MachineEntity, src: BlueprintSource) -> Option<MaxRates> {
    let cycle = cycle_ticks(m, src);
    if cycle <= 0.0 {
        return None; // sinks and servers run no cycle
    }
    let def = work(m);
    let mut takes = PerMinute::new();
    for slot in slots_of(work(m)) {
        takes.insert(
            slot.kind.key().to_string(),
            per(cycle, slot_per_cycle(m, slot)),
        );
    }
    let mut makes = PerMinute::new();
    if let Some(writes) = def.writes_code {
        makes.insert(def.output.unwrap().key().to_string(), per(cycle, writes.blocks));
        makes.insert("bug".into(), per(cycle, writes.blocks * writes.bugs * BUGS.rate));
    } else if let Some(points) = def.points {
        makes.insert("points".into(), per(cycle, points));
    } else if let Some(a) = def.answers {
        takes.insert("ticket".into(), per(cycle, a.batch));
        makes.insert(def.output.unwrap().key().to_string(), per(cycle, a.requests as f64));
        makes.insert("bug".into(), per(cycle, a.bugs as f64));
    } else if let (Some(out), Some(blocks)) = (def.output, def.tests_code) {
        makes.insert(out.key().to_string(), per(cycle, 1.0 / blocks));
        makes.insert(ItemKind::Code.key().to_string(), per(cycle, 1.0));
    } else if let Some(out) = def.output.or(def.sells) {
        // a product agent has an idea of its own to go with every request
        let each = if m.ty == MachineType::ProductAgent { 2.0 } else { team_size(m.ty) * def.batch.unwrap_or(1) as f64 };
        makes.insert(out.key().to_string(), per(cycle, each));
        let docs = m.model.as_deref().filter(|_| def.agent == Some(AgentRole::Coder)).map_or(0.0, |id| get_model(id).docs_per_block);
        if docs > 0.0 {
            makes.insert(ItemKind::Docs.key().to_string(), per(cycle, docs * team_size(m.ty)));
        }
    }
    Some(MaxRates {
        inp: takes,
        out: makes,
    })
}

// ------------------------------------------------------------------ slowest link

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Limit {
    Power,
    Compute,
}

/// One kind of machine on the way to the shipping dock, and how many features per minute it could feed.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkView {
    #[serde(rename = "type")]
    pub ty: MachineType,
    pub name: &'static str,
    /// what they are set to make, if they could make something else
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recipe: Option<&'static str>,
    /// machines of this type on the map
    pub count: usize,
    /// features per minute all of them could support at their current speed, inputs never short
    pub features_per_minute: f64,
    /// what slows them below full speed right now, if anything
    pub limited_by: Option<Limit>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SlowestLink {
    pub links: Vec<LinkView>,
    pub slowest: Option<LinkView>,
}

/// Everything a building can be set to do: most do one thing, some have recipes.
fn jobs() -> impl Iterator<Item = (MachineType, Option<&'static str>, &'static BuildingDef)> {
    MachineType::ALL.into_iter().flat_map(|ty| {
        let def = building(ty);
        let one = def.recipes.is_empty().then_some((ty, None, def));
        one.into_iter().chain(def.recipes.iter().map(move |r| (ty, Some(r.id), &r.work)))
    })
}

/// Item kinds that end up in a feature, with how many of each one feature takes.
fn units_per_feature(machines: &[&MachineEntity], src: BlueprintSource) -> IndexMap<String, f64> {
    let mut units = IndexMap::from([("feature".to_string(), 1.0)]);
    // Walk back from features: a producer of a known kind makes its input kind known too.
    let mut changed = true;
    while changed {
        changed = false;
        for (ty, id, def) in jobs() {
            let Some(output) = def.output.map(|o| o.key()) else {
                continue;
            };
            if !units.contains_key(output) {
                continue;
            }
            for slot in slots_of(def) {
                let kind = slot.kind.key();
                if units.contains_key(kind) {
                    continue;
                }
                // Agents' and offices' input per output depends on their model or recipe: average the ones on the map.
                let (mut in_sum, mut out_sum) = (0.0, 0.0);
                for m in machines.iter().filter(|m| m.ty == ty && recipe_of(m).map(|r| r.id) == id) {
                    if let Some(r) = machine_max_rates(m, src) {
                        in_sum += r.inp.get(kind).copied().unwrap_or(0.0);
                        out_sum += r.out.get(output).copied().unwrap_or(0.0);
                    }
                }
                let ratio = if out_sum > 0.0 {
                    in_sum / out_sum
                } else if slot.per_cycle != 0.0 {
                    slot.per_cycle
                } else {
                    1.0
                };
                let v = units[output] * ratio;
                units.insert(kind.to_string(), v);
                changed = true;
            }
        }
    }
    units
}

/// The production chain from raw data to the shipping dock, one entry per machine type and recipe, and the one that caps
/// how many features per minute the line can ship.
pub fn slowest_link(w: &mut World) -> SlowestLink {
    let ids: Vec<u32> = w
        .state
        .entities
        .values()
        .filter_map(|e| e.as_machine().map(|m| m.id))
        .collect();
    let units = {
        let machines: Vec<&MachineEntity> =
            ids.iter().map(|id| w.state.machine(*id).unwrap()).collect();
        units_per_feature(&machines, Some(&w.state.blueprints))
    };
    let mut by_type: IndexMap<(MachineType, Option<&'static str>), LinkView> = IndexMap::new();
    for id in ids {
        let m = w.state.machine(id).unwrap();
        let Some(r) = machine_max_rates(m, Some(&w.state.blueprints)) else {
            continue;
        };
        let ty = m.ty;
        let def = work(m);
        let recipe = recipe_of(m).filter(|_| known_recipes(w, ty).nth(1).is_some());
        // A machine's place in the chain is what it makes, or for a checker like the reviewer, what it takes.
        let kind = match (def.output, def.input) {
            (Some(o), _) if units.contains_key(o.key()) => o.key(),
            (_, Some(i)) if units.contains_key(i.kind.key()) => i.kind.key(),
            _ => continue,
        };
        let per_min = if def.output.map(|o| o.key()) == Some(kind) {
            r.out.get(kind)
        } else {
            r.inp.get(kind)
        };
        let per_min = per_min.copied().unwrap_or(0.0);
        let speed = if w.state.machine(id).is_some() {
            w.speed_of(id)
        } else {
            1.0
        };
        let mut link = by_type.get(&(ty, recipe.map(|r| r.id))).cloned().unwrap_or(LinkView {
            ty,
            name: def.name,
            recipe: recipe.map(|r| r.name),
            count: 0,
            features_per_minute: 0.0,
            limited_by: None,
        });
        link.count += 1;
        link.features_per_minute += (per_min * speed) / units[kind];
        if link.limited_by.is_none() && w.fed(id) < 1.0 {
            let power = if needs_power(def) {
                w.ratio_of(id, LineType::PowerLine).unwrap_or(0.0)
            } else {
                1.0
            };
            let compute = if needs_compute(def) {
                w.ratio_of(id, LineType::ComputeLine).unwrap_or(0.0)
            } else {
                1.0
            };
            link.limited_by = Some(if power <= compute {
                Limit::Power
            } else {
                Limit::Compute
            });
        }
        by_type.insert((ty, recipe.map(|r| r.id)), link);
    }
    let mut links: Vec<LinkView> = by_type.into_values().collect();
    // Stable sort, highest first, like Array.prototype.sort.
    links.sort_by(|a, b| {
        b.features_per_minute
            .partial_cmp(&a.features_per_minute)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let slowest = links.last().cloned();
    SlowestLink { links, slowest }
}
