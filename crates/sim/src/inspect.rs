//! Read-only views of the simulation for any UI. Every number a player sees about a machine or a
//! network is computed here, so a new renderer only has to draw these, never re-derive game rules.
//! The views serialize to the same JSON as the TypeScript sim's views did.

use std::collections::HashMap;

use indexmap::IndexMap;
use serde::Serialize;

use crate::blueprint::{
    BlueprintCheck, applied_blueprint, blueprint_effect, check_blueprint, draft_blueprint,
    model_designer_unlocked, with_blueprint,
};
use crate::cash::{charges, money, price_at, price_of, research_price};
use crate::jobs::{in_a_shop, job_at, over_budget};
use crate::company::{Standing, feature_value, hype_multiple, points_of, product_value, standings};
use crate::config::{
    AgentRole, AgentStats, BLUEPRINT_HEIGHT, Check, BLUEPRINT_WIDTH, CASH, ConnectionType, FAKE_GREEN_TIP,
    BUGS, FUTURE_ROUNDS, HISTORY, LadderStep, Level, LinkDef, MILESTONES, ModelId, NARRATOR_VOICES, Opens, PIECES, PieceType,
    PRODUCTS, PlacedPiece, PortKind, ProductGoal, RESEARCH, RecipeDef, STARTING_MODELS, STARTING_ROUND, SUBJECTS, Sink, TICKS_PER_MINUTE,
    TICKS_PER_SECOND, TUTORIAL, UPGRADES, Unit, building, connection, get_model, milestone,
    stall_alert_ticks, stall_tip, tiers_of, upgrade_def, BENCHMARK, Quirk, Treatment,
};
use crate::entities::{
    accepts_kind, compute_demand, cycle_ticks, entity_name, has_filter, input_capacity, item_words, words_inside,
    input_per_cycle, is_agent, needs_compute, needs_power, power_demand, size_of, work,
    slot_capacity, slot_per_cycle, slot_takes, slots_of, team_size,
};
use crate::grid::{DX, DY, js_round, opposite};
use crate::humans::ladder_position;
use crate::areas::{area_at, compute_factor};
use crate::layout::in_reach;
use crate::links::{interval, link_of, link_tier, partner, peer_of};
use crate::ports::{Port, ports_of};
use crate::rates::machine_max_rates;
use crate::clients::has_learned;
use crate::recipes::{open_recipes, recipe_hint, recipe_of};
use crate::research::{known, subject};
use crate::sprints::opens_when;
use crate::stages::generation::is_burner;
use crate::stages::machines::model_ready;
use crate::stages::routing::out_port;
use crate::staff::{catch_chance, everybody, level_hint, name_of, posts_of, refusal, signed_off, staff_speed};
use crate::tutorial::{is_unlocked, required_milestone, unlocked_types};
use crate::types::{
    Benchmark, BlueprintSource, Dir, Entity, EntityType, GameState, ItemKind, Layer, LineEntity, LineType,
    MachineEntity, MachineType, StallReason, Worker, src,
};
use crate::upgrades::{
    ProductProgress, best_tier, next_pitch, owns_upgrade, pitch_model_ready, pitch_product, tier_open,
    upgrade_available, upgrade_offered, upgrade_supply,
};
use crate::world::{NetworkInfo, World};

/// A number as JavaScript prints it in a template string.
pub fn js_num(n: f64) -> String {
    if n == 0.0 {
        "0".into()
    } else if n.is_nan() {
        "NaN".into()
    } else if n.is_infinite() {
        if n > 0.0 {
            "Infinity".into()
        } else {
            "-Infinity".into()
        }
    } else {
        format!("{n}")
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NetLink {
    pub demand: f64,
    pub connected: bool,
    pub ratio: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BufferView {
    pub count: usize,
    pub capacity: f64,
    pub per_cycle: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct SupplyView {
    pub amount: f64,
    pub unit: Unit,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfficeView {
    pub bugs: usize,
    pub bug_storage: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MachineView {
    pub speed: f64,
    pub power: Option<NetLink>,
    pub compute: Option<NetLink>,
    /// items waiting in the input buffer, and how many it holds
    pub buffer: Option<BufferView>,
    /// what the machine supplies to its network right now (generators, servers)
    pub supplies: Option<SupplyView>,
    /// generators: burning a piece of coal right now
    #[serde(skip_serializing_if = "Option::is_none")]
    pub burning: Option<bool>,
    /// coders: the failure rate on the model's spec sheet (quirks not included, by design)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure_rate: Option<f64>,
    pub jammed: bool,
    /// offices: the bugs in storage
    #[serde(skip_serializing_if = "Option::is_none")]
    pub office: Option<OfficeView>,
    /// managers: how many agents they speed up, and by how much right now, as a share
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manages: Option<ManagesView>,
    /// agents with a manager in reach: how much faster it makes them, as a share
    #[serde(skip_serializing_if = "Option::is_none")]
    pub managed: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ManagesView {
    pub agents: usize,
    pub boost: f64,
}

/// Somebody who works for the company.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonView {
    pub id: u32,
    pub name: &'static str,
    pub level: Level,
    /// "Junior"
    pub title: &'static str,
    pub speed: f64,
}

fn person(s: &Worker) -> PersonView {
    PersonView { id: s.id, name: name_of(s.id), level: s.level, title: s.level.def().name, speed: s.level.def().speed }
}

/// Somebody the agency offers for a post.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HireView {
    pub level: Level,
    pub title: &'static str,
    pub speed: f64,
    /// $ once
    pub price: f64,
    /// why not: the agency doesn't have them yet, they are not good enough for this post, there is no post free
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locked: Option<String>,
    pub affordable: bool,
}

/// The posts of a building: who has them, and who could.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PostsView {
    pub count: usize,
    /// "Junior": this level or better
    pub from: &'static str,
    /// an agent does the work, and somebody may sign it off
    pub optional: bool,
    pub people: Vec<PersonView>,
    /// how fast the building works because of who is in it (0 with nobody)
    pub speed: f64,
    /// where somebody signs off: chance they catch what the agent got wrong, 0..1
    #[serde(skip_serializing_if = "Option::is_none")]
    pub catch_chance: Option<f64>,
    pub hire: Vec<HireView>,
    /// people without a post who would do here
    pub bench: Vec<PersonView>,
}

/// The posts of a placed building, or None if nobody works in it.
pub fn posts_view(w: &World, id: u32) -> Option<PostsView> {
    let m = machine_of(w, id)?;
    let posts = posts_of(&w.state, m)?;
    let paying = charges(&w.state);
    let hire = Level::ALL.into_iter().map(|level| {
        let def = level.def();
        let price = if paying { def.price } else { 0.0 };
        let locked = refusal(&w.state, m, level).or_else(|| level_hint(&w.state, level));
        HireView { level, title: def.name, speed: def.speed, price, affordable: locked.is_none() && (!paying || w.state.company.cash >= price), locked }
    });
    Some(PostsView {
        count: posts.count,
        from: posts.from.def().name,
        optional: posts.optional,
        people: m.staff.iter().map(person).collect(),
        speed: staff_speed(m),
        catch_chance: signed_off(m).then(|| catch_chance(m, cycle_ticks(m, src(&w.state)))),
        hire: hire.collect(),
        bench: w.state.bench.iter().filter(|s| s.level >= posts.from).map(person).collect(),
    })
}

/// Everybody the company has, and the building where they work. None: they wait for a post.
pub fn people_view(w: &World) -> Vec<(PersonView, Option<u32>)> {
    everybody(&w.state).map(|(s, at)| (person(s), at)).collect()
}

fn machine_of(w: &World, id: u32) -> Option<&MachineEntity> {
    w.state.machine(id)
}

pub fn describe_machine(w: &mut World, id: u32) -> Option<MachineView> {
    let m = machine_of(w, id)?.clone();
    let p_net = w.network_of(id, LineType::PowerLine);
    let c_net = w.network_of(id, LineType::ComputeLine);
    let s = src(&w.state);
    let power = needs_power(work(&m)).then(|| NetLink {
        demand: power_demand(&m, s),
        connected: p_net.is_some(),
        ratio: p_net.as_ref().map_or(0.0, |n| n.ratio),
    });
    let compute = needs_compute(work(&m)).then(|| NetLink {
        demand: compute_demand(&m, s),
        connected: c_net.is_some(),
        ratio: c_net.as_ref().map_or(0.0, |n| n.ratio),
    });
    let capacity = input_capacity(&m);
    let def = work(&m);
    let boost = upgrade_supply(&w.state, m.ty) * compute_factor(&w.state, m.x, m.y);
    let supplies = def.supplies.map(|r| match r.unit {
        Unit::MW => SupplyView {
            amount: if m.burn > 0.0 || !is_burner(m.ty) { r.amount * boost } else { 0.0 },
            unit: Unit::MW,
        },
        _ => SupplyView {
            amount: r.amount * boost * p_net.as_ref().map_or(if needs_power(work(&m)) { 0.0 } else { 1.0 }, |n| n.ratio),
            unit: r.unit,
        },
    });
    Some(MachineView {
        speed: w.speed_of(id),
        power,
        compute,
        buffer: (capacity != 0.0).then(|| BufferView {
            count: m.input.len(),
            capacity,
            per_cycle: input_per_cycle(&m),
        }),
        supplies,
        burning: def
            .supplies
            .filter(|_| is_burner(m.ty))
            .map(|_| m.burn > 0.0),
        failure_rate: (def.agent == Some(AgentRole::Coder))
            .then(|| get_model(m.model.as_deref().unwrap()).defect_rate),
        jammed: m.jammed,
        office: def.writes_code.map(|_| OfficeView {
            bugs: m.bugs.as_ref().map_or(0, Vec::len),
            bug_storage: BUGS.storage,
        }),
        manages: def.manages.map(|d| ManagesView {
            agents: w.layout().managers.values().filter(|bosses| bosses.contains(&id)).count(),
            boost: d.boost * w.speed_of(id),
        }),
        managed: Some(w.management(id) - 1.0).filter(|boost| *boost > 0.0),
    })
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LadderStepView {
    pub name: &'static str,
    pub current: bool,
    pub unlocked: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomateView {
    pub name: &'static str,
    pub unlocked: bool,
    pub price: f64,
    pub payback_seconds: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LadderView {
    pub steps: Vec<LadderStepView>,
    pub automate: Option<AutomateView>,
}

/// A building's place on its job ladder (Design doc: "From humans to AI"), or None if it has none.
pub fn ladder_view(w: &World, id: u32) -> Option<LadderView> {
    let m = machine_of(w, id)?;
    let pos = ladder_position(m.ty)?;
    let buildable = unlocked_types(&w.state);
    let up = pos.ladder.get(pos.index + 1);
    Some(LadderView {
        steps: pos
            .ladder
            .iter()
            .enumerate()
            .map(|(i, st)| LadderStepView {
                name: building(st.ty).name,
                current: i == pos.index,
                unlocked: buildable.contains(&st.ty.into()),
            })
            .collect(),
        automate: up.map(|up| {
            let (price, payback_seconds) = automate_payback(w, m, up);
            AutomateView {
                name: building(up.ty).name,
                unlocked: buildable.contains(&up.ty.into()),
                price,
                payback_seconds,
            }
        }),
    })
}

/// What automating `m` into `up` costs, and how long the extra code takes to pay it back.
fn automate_payback(w: &World, m: &MachineEntity, up: &LadderStep) -> (f64, Option<f64>) {
    let st = &w.state;
    let price = if charges(st) {
        up.price.unwrap_or(0.0)
    } else {
        0.0
    };
    let mut next = m.clone();
    next.ty = up.ty;
    if building(up.ty).agent.is_some() && next.model.is_none() {
        next.model = st.unlocked_models.last().cloned();
    }
    let out = |x: &MachineEntity| machine_max_rates(x, src(st)).and_then(|r| r.out.get("code").copied()).unwrap_or(0.0) * staff_speed(x);
    let gain_per_minute = (out(&next) - out(m)) * revenue_per_block(w);
    let payback = if price == 0.0 {
        Some(0.0)
    } else if gain_per_minute > 0.0 {
        Some((price / gain_per_minute) * 60.0)
    } else {
        None
    };
    (price, payback)
}

/// $ of revenue one code block brings in once it ships inside a feature.
fn revenue_per_block(w: &World) -> f64 {
    (feature_value(&w.state) * CASH.revenue_share)
        / building(MachineType::ProductStudio).input.unwrap().per_cycle
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkforceView {
    /// share of recent code written by humans, 0..1
    pub human_work: f64,
    /// people in a post
    pub at_work: usize,
    /// people without one
    pub bench: usize,
    /// agents in buildings on the campus
    pub agents: usize,
}

/// The company's people and agents, for a top-bar meter and the lobby.
pub fn workforce(w: &World) -> WorkforceView {
    let machines = || w.state.entities.values().filter_map(|e| e.as_machine());
    WorkforceView {
        human_work: w.state.stats.human_work.unwrap_or(1.0),
        at_work: machines().map(|m| m.staff.len()).sum(),
        bench: w.state.bench.len(),
        agents: machines().filter(|m| building(m.ty).agent.is_some() && !building(m.ty).small).map(|m| team_size(m.ty) as usize).sum(),
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkUsage {
    pub kind: LineType,
    pub unit: Unit,
    /// what the network can deliver: supply, capped by its weakest line
    pub produced: f64,
    /// what is actually used: demand, capped by what is produced
    pub consumed: f64,
    pub demand: f64,
    /// part of the demand that is a training run (compute only)
    pub training_demand: f64,
    /// demand not met
    pub shortfall: f64,
    pub satisfied: f64,
    pub capacity: f64,
    /// true when the line limit, not supply, caps the network
    pub capacity_bound: bool,
    pub machines: usize,
}

pub fn network_usage(w: &mut World, net: &NetworkInfo) -> NetworkUsage {
    let produced = net.supply.min(net.capacity);
    let mut training_demand = 0.0;
    if net.kind == LineType::ComputeLine {
        if let Some(t) = w.state.training.clone() {
            if w.compute_network_at(t.x, t.y).map(|n| n.index) == Some(net.index) {
                training_demand = RESEARCH
                    .iter()
                    .find(|r| r.id == t.research)
                    .unwrap()
                    .compute_demand;
            }
        }
    }
    NetworkUsage {
        kind: net.kind,
        unit: net.kind.unit(),
        produced,
        consumed: net.demand.min(produced),
        demand: net.demand,
        training_demand,
        shortfall: (net.demand - produced).max(0.0),
        satisfied: net.ratio,
        capacity: net.capacity,
        capacity_bound: net.supply > net.capacity,
        machines: net.machines.len(),
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LineCapacity {
    pub capacity: f64,
    pub tier: &'static str,
    pub name: &'static str,
    pub unit: Unit,
}

/// The capacity of one line cell's tier.
pub fn line_capacity(line: &LineEntity) -> LineCapacity {
    let tier = &tiers_of(ConnectionType::of(line.ty.into()).unwrap())[line.tier];
    LineCapacity {
        capacity: tier.capacity,
        tier: tier.id,
        name: tier.name,
        unit: line.ty.unit(),
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TierView {
    pub tier: usize,
    pub name: &'static str,
    /// items/s for belts, MW or tok/s for lines
    pub capacity: f64,
    /// $ per cell (0 in a sandbox)
    pub price: f64,
    pub open: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ConnectionTiers {
    /// the tier the build tool lays now (the fastest open)
    pub lay: usize,
    pub tiers: Vec<TierView>,
}

/// Every tier of belts or lines of `ty`, and the one the build tool lays now (the fastest open).
pub fn connection_tiers(w: &World, ty: ConnectionType) -> ConnectionTiers {
    let free = !charges(&w.state);
    ConnectionTiers {
        lay: best_tier(&w.state, ty),
        tiers: tiers_of(ty)
            .iter()
            .enumerate()
            .map(|(i, t)| TierView {
                tier: i,
                name: t.name,
                capacity: t.capacity,
                price: if free {
                    0.0
                } else {
                    price_of(ty.entity_type(), i)
                },
                open: tier_open(&w.state, ty, i),
            })
            .collect(),
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PortView {
    #[serde(flatten)]
    pub port: Port,
    /// a belt or line of the right kind is on the outside cell, facing the right way
    pub connected: bool,
}

/// A machine's ports, and whether each one has a belt or line plugged in.
pub fn describe_ports(w: &mut World, m: &MachineEntity) -> Vec<PortView> {
    ports_of(m.ty, m.x, m.y, m.dir)
        .into_iter()
        .map(|p| {
            let connected = match p.kind {
                PortKind::Power => w.id_at(p.ox, p.oy, Layer::PowerLine).is_some(),
                PortKind::Compute => w.id_at(p.ox, p.oy, Layer::ComputeLine).is_some(),
                _ => {
                    let inward = opposite(p.side);
                    match w.entity_at(p.ox, p.oy, Layer::Building) {
                        Some(Entity::Belt(b)) => {
                            if p.kind == PortKind::In {
                                b.dir == inward
                            } else {
                                b.dir != inward
                            }
                        }
                        _ => false,
                    }
                }
            };
            PortView { port: p, connected }
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KindRate {
    pub kind: String,
    pub per_minute: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Carries {
    pub amount: f64,
    pub unit: Unit,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildingTypeView {
    pub name: &'static str,
    pub summary: &'static str,
    pub size: i32,
    /// at full speed, per minute
    pub takes: Vec<KindRate>,
    pub makes: Vec<KindRate>,
    pub power: Option<f64>,
    pub compute: Option<f64>,
    pub supplies: Option<SupplyView>,
    /// lines and belts: what one carries
    #[serde(skip_serializing_if = "Option::is_none")]
    pub carries: Option<Carries>,
    /// coders: the failure rate on the model's spec sheet
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure_rate: Option<f64>,
    /// how many ports of each kind it has
    pub ports: IndexMap<PortKind, usize>,
    /// buildings: what it needs and what it makes, in words (absent for belts and lines)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub io: Option<BuildingIoView>,
    /// $ to build one (one cell for belts and lines)
    pub price: f64,
}

/// What a building type does, for a build menu or a placement preview: no instance needed.
/// Agents use `model`'s blueprint from `src` (None: the plain spec sheet).
pub fn describe_building_type(
    ty: EntityType,
    model: Option<&str>,
    src: BlueprintSource,
    tier: usize,
) -> BuildingTypeView {
    let model = model.unwrap_or(STARTING_MODELS[0]);
    let tier_def = ConnectionType::of(ty).and_then(|c| tiers_of(c).get(tier));
    let summary = match ty {
        EntityType::Machine(m) => building(m).summary,
        other => connection(other).unwrap().summary,
    };
    let mut view = BuildingTypeView {
        name: tier_def.map_or(entity_name(ty), |t| t.name),
        summary,
        size: size_of(ty),
        takes: vec![],
        makes: vec![],
        power: None,
        compute: None,
        supplies: None,
        carries: None,
        failure_rate: None,
        ports: IndexMap::new(),
        io: None,
        price: price_of(ty, if tier_def.is_some() { tier } else { 0 }),
    };
    let mt = match ty {
        EntityType::Machine(mt) => mt,
        other => {
            let unit = match other {
                EntityType::Belt => Unit::ItemsS,
                EntityType::Line(l) => l.unit(),
                EntityType::Machine(_) => unreachable!(),
            };
            view.carries = tier_def.map(|t| Carries {
                amount: t.capacity,
                unit,
            });
            return view;
        }
    };
    if let Some(l) = link_of(ty) {
        let t = &l.tiers[tier.min(l.tiers.len() - 1)];
        view.name = t.name;
        view.price = price_of(ty, tier);
        view.carries = Some(Carries { amount: t.capacity, unit: link_unit(l) });
    }
    // A stand-in instance, so the per-instance helpers give the type's numbers.
    let m = MachineEntity::stand_in(mt, is_agent(ty).then(|| model.to_string()));
    if let Some(rates) = machine_max_rates(&m, src) {
        view.takes = rates
            .inp
            .iter()
            .map(|(k, v)| KindRate {
                kind: k.clone(),
                per_minute: *v,
            })
            .collect();
        view.makes = rates
            .out
            .iter()
            .map(|(k, v)| KindRate {
                kind: k.clone(),
                per_minute: *v,
            })
            .collect();
    }
    if needs_power(work(&m)) {
        view.power = Some(power_demand(&m, src));
    }
    if needs_compute(work(&m)) {
        view.compute = Some(compute_demand(&m, src));
    }
    let def = building(mt);
    view.supplies = def.supplies.map(|s| SupplyView {
        amount: s.amount,
        unit: s.unit,
    });
    if def.agent == Some(AgentRole::Coder) {
        view.failure_rate = Some(get_model(model).defect_rate);
    }
    for p in ports_of(m.ty, m.x, m.y, m.dir) {
        *view.ports.entry(p.kind).or_insert(0) += 1;
    }
    view.io = Some(io_of(&m, src));
    view
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum IoWhat {
    Item,
    Crew,
    Power,
    Compute,
    Training,
    Research,
    Ship,
    Nothing,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct IoLine {
    /// what flows: an item kind, power, compute, people for its posts, training progress, ...
    pub what: IoWhat,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<ItemKind>,
    /// per minute for items, how many for people, MW or tok/s for power and compute
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount: Option<f64>,
    /// where it connects, if through a port
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<PortKind>,
    /// one line for the player
    pub text: String,
}

impl IoLine {
    fn new(what: IoWhat, text: impl Into<String>) -> IoLine {
        IoLine {
            what,
            kind: None,
            amount: None,
            port: None,
            text: text.into(),
        }
    }
}

/// What a building needs to run and what it gives back: the answer to "what does this do?".
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BuildingIoView {
    pub needs: Vec<IoLine>,
    pub makes: Vec<IoLine>,
}

fn port_words(k: PortKind) -> &'static str {
    match k {
        PortKind::In => "input port",
        PortKind::Out => "output port",
        PortKind::Reject => "reject port",
        PortKind::Bug => "bug port",
        PortKind::Pass => "pass port",
        PortKind::Filter => "filter port",
        PortKind::Overflow => "overflow port",
        PortKind::Power => "power port",
        PortKind::Compute => "compute port",
    }
}

fn kind_names(k: ItemKind) -> &'static str {
    match k {
        ItemKind::Coal => "coal",
        ItemKind::Data => "data",
        ItemKind::Code => "code blocks",
        ItemKind::Feature => "features",
        ItemKind::AiFeature => "AI features",
        ItemKind::Integration => "integrations",
        ItemKind::App => "apps",
        ItemKind::EvalReport => "eval reports",
        ItemKind::Platform => "platforms",
        ItemKind::AgentSuite => "agent suites",
        ItemKind::Company => "companies",
        ItemKind::Docs => "docs",
        ItemKind::Story => "user stories",
        ItemKind::Request => "client requests",
        ItemKind::DesignedStory => "designed stories",
        ItemKind::PlannedStory => "planned stories",
        ItemKind::CorrectedStory => "corrected stories",
        ItemKind::AcceptedFeature => "accepted features",
        ItemKind::Paper => "research papers",
        ItemKind::ReviewedPaper => "reviewed papers",
        ItemKind::Bug => "bugs",
        ItemKind::Application => "applications",
        ItemKind::JobCard => "job cards",
        ItemKind::Placement => "placements",
    }
}

/// A rate rounded to one decimal, as the player reads it.
pub fn rate(n: f64) -> String {
    js_num(js_round(n * 10.0) / 10.0)
}

/// Inputs and outputs of a building, at full speed, for the build card, the toolbar and the
/// inspector. `m` is a stand-in or a placed machine: once people work in it, it makes what those people make.
fn io_of(m: &MachineEntity, src: BlueprintSource) -> BuildingIoView {
    let def = work(m);
    let mut rates = machine_max_rates(m, src);
    if let Some(r) = rates.as_mut().filter(|_| !m.staff.is_empty()) {
        r.inp.values_mut().chain(r.out.values_mut()).for_each(|n| *n *= staff_speed(m));
    }
    let mut needs = vec![];
    let mut makes = vec![];
    let port = |k: PortKind| format!(" ({})", port_words(k));

    if let Some(l) = &def.link {
        let t = link_tier(m).unwrap_or(&l.tiers[0]);
        let (what, thing) = match l.carries {
            ConnectionType::Belt => (IoWhat::Item, "Items"),
            ConnectionType::PowerLine => (IoWhat::Power, "Power"),
            ConnectionType::ComputeLine => (IoWhat::Compute, "Compute"),
        };
        let line = |text: String| IoLine {
            amount: Some(t.capacity),
            port: def.ports.first().map(|p| p.kind),
            ..IoLine::new(what, text)
        };
        let much = format!("{} {}", js_num(t.capacity), link_unit(l).key());
        return match (l.carries, l.entrance) {
            (ConnectionType::Belt, true) => BuildingIoView {
                needs: vec![line(format!("{thing} from one belt: up to {much} (input port)"))],
                makes: vec![IoLine::new(what, "The same items, at the other end")],
            },
            (ConnectionType::Belt, false) => BuildingIoView {
                needs: vec![IoLine::new(what, "Items from its entrance")],
                makes: vec![line(format!("{thing} on one belt: up to {much} (output port)"))],
            },
            _ => BuildingIoView {
                needs: vec![line(format!("A {} at each end", entity_name(l.carries.entity_type()).to_lowercase()))],
                makes: vec![line(format!("{thing} both ways: up to {much} for the whole network"))],
            },
        };
    }
    if def.sink == Some(Sink::Destroy) {
        let mut l = IoLine::new(
            IoWhat::Item,
            if def.small { "Any paper a belt brings, from any side" } else { "Anything a belt brings, from any side" },
        );
        l.port = Some(PortKind::In);
        needs.push(l);
    } else if def.routes {
        let inputs = def.ports.iter().filter(|p| p.kind == PortKind::In).count();
        let mut l = IoLine::new(
            IoWhat::Item,
            if inputs > 1 {
                format!("Any items: from up to {inputs} belts, one from each in turn")
            } else {
                "Any items: from one belt".to_string()
            },
        );
        l.port = Some(PortKind::In);
        needs.push(l);
        makes.extend(routed(m));
    } else {
        for slot in slots_of(work(m)) {
            let kind = slot.kind;
            let mut names = vec![item_words(kind).to_string()];
            names.extend(
                slot.also_accepts
                    .iter()
                    .map(|k| words_inside(*k)),
            );
            let name = if def.sink == Some(Sink::Ship) {
                "Any product".to_string()
            } else {
                names.join(" or ")
            };
            let per_min = rates
                .as_ref()
                .and_then(|r| r.inp.get(kind.key()).copied())
                .filter(|v| *v != 0.0);
            let spc = slot_per_cycle(m, slot);
            let detail = match per_min {
                Some(p) => format!(": {}/min", rate(p)),
                None if spc != 0.0 => format!(": {} per cycle", js_num(spc)),
                None => ", as many as arrive".to_string(),
            };
            needs.push(IoLine {
                what: IoWhat::Item,
                kind: Some(kind),
                amount: per_min,
                port: Some(PortKind::In),
                text: format!("{name}{detail}{}", port(PortKind::In)),
            });
        }
    }
    if let Some(a) = def.answers {
        let per_min = rates.as_ref().and_then(|r| r.inp.get("ticket").copied());
        needs.push(IoLine {
            what: IoWhat::Nothing,
            kind: None,
            amount: per_min,
            port: None,
            text: format!("Customer tickets: {}/min, {} at a time. They come by themselves", rate(per_min.unwrap_or(0.0)), js_num(a.batch)),
        });
    }
    if let Some(posts) = def.posts.filter(|p| !p.optional) {
        let who = if posts.from == Level::Junior { "Somebody hired".to_string() } else { format!("A {} or better, hired", posts.from.def().name.to_lowercase()) };
        let room = if posts.count > 1 { format!(", {} at most", posts.count) } else { String::new() };
        let mut line = IoLine::new(IoWhat::Crew, format!("{who}{room}. The better they are, the faster it works"));
        line.amount = Some(m.staff.len() as f64);
        needs.push(line);
    }
    if needs_power(work(m)) {
        let mw = power_demand(m, src);
        needs.push(IoLine {
            what: IoWhat::Power,
            kind: None,
            amount: Some(mw),
            port: Some(PortKind::Power),
            text: format!("Power: {} MW{}", rate(mw), port(PortKind::Power)),
        });
    }
    if needs_compute(work(m)) {
        let tok = compute_demand(m, src);
        needs.push(IoLine {
            what: IoWhat::Compute,
            kind: None,
            amount: Some(tok),
            port: Some(PortKind::Compute),
            text: format!("Compute: {} tok/s{}", rate(tok), port(PortKind::Compute)),
        });
    }
    if let Some(model) = def.requires_model {
        needs.push(IoLine::new(IoWhat::Training, format!("Model {model}, trained")));
    }
    if def.labels_training.is_some() {
        needs.push(IoLine::new(
            IoWhat::Training,
            "A training run in progress (Start training run…)",
        ));
    }

    if let Some(blocks) = def.tests_code {
        let of = |kind: ItemKind| rates.as_ref().and_then(|r| r.out.get(kind.key()).copied()).unwrap_or(0.0);
        let line = |kind, amount, pk, text: String| IoLine {
            what: IoWhat::Item,
            kind: Some(kind),
            amount,
            port: Some(pk),
            text: format!("{text}{}", port(pk)),
        };
        let (code, report) = (of(ItemKind::Code), def.output.expect("eval benches write reports"));
        makes.push(line(ItemKind::Code, Some(code), PortKind::Pass, format!("Good code blocks: up to {}/min", rate(code))));
        makes.push(line(
            report,
            Some(of(report)),
            PortKind::Out,
            format!("{}: up to {}/min, one every {} blocks", item_words(report), rate(of(report)), js_num(blocks)),
        ));
        makes.push(line(ItemKind::Code, None, PortKind::Reject, "Defective blocks, fake-green ones too".into()));
    } else if let Some(output) = def.output {
        let per_min = rates
            .as_ref()
            .and_then(|r| r.out.get(output.key()).copied())
            .unwrap_or(0.0);
        let reviews = def.ports.iter().any(|p| p.kind == PortKind::Reject);
        makes.push(IoLine {
            what: IoWhat::Item,
            kind: Some(output),
            amount: Some(per_min),
            port: Some(PortKind::Out),
            text: if reviews {
                format!(
                    "Checked {}: up to {}/min{}",
                    words_inside(output),
                    rate(per_min),
                    port(PortKind::Out)
                )
            } else {
                format!(
                    "{}: {}/min{}",
                    item_words(output),
                    rate(per_min),
                    port(PortKind::Out)
                )
            },
        });
        if reviews {
            makes.push(IoLine {
                what: IoWhat::Item,
                kind: Some(if m.ty == MachineType::DemoRoom { ItemKind::CorrectedStory } else { output }),
                amount: None,
                port: Some(PortKind::Reject),
                text: match def.checks {
                    Some(Check::Read) => format!("People it doubts, fabricated or not{}", port(PortKind::Reject)),
                    Some(Check::Call) => format!("Fabricated applications{}", port(PortKind::Reject)),
                    None if m.ty == MachineType::DemoRoom => format!("Corrected stories, for what the client didn't ask for{}", port(PortKind::Reject)),
                    None => format!("Defective blocks it catches{}", port(PortKind::Reject)),
                },
            });
        }
    }
    if let Some(how) = def.treats {
        makes.push(IoLine::new(
            IoWhat::Nothing,
            match how {
                Treatment::Finish => "Half-finished blocks come out finished; the rest as they went in",
                Treatment::Sign => "All of it comes out signed off",
                Treatment::Simplify => "Over-engineered blocks come out as 2; the rest as they went in",
            },
        ));
    }
    if def.writes_code.is_some() || def.answers.is_some() {
        let per_min = rates
            .as_ref()
            .and_then(|r| r.out.get("bug").copied())
            .unwrap_or(0.0);
        makes.push(IoLine {
            what: IoWhat::Item,
            kind: Some(ItemKind::Bug),
            amount: Some(per_min),
            port: Some(PortKind::Bug),
            text: format!(
                "Bugs: about {}/min{}. Full storage stops it",
                rate(per_min),
                port(PortKind::Bug)
            ),
        });
    }
    if let Some(s) = def.supplies {
        let (what, pk, word) = if s.unit == Unit::MW {
            (IoWhat::Power, PortKind::Power, "Power")
        } else {
            (IoWhat::Compute, PortKind::Compute, "Compute")
        };
        makes.push(IoLine {
            what,
            kind: None,
            amount: Some(s.amount),
            port: Some(pk),
            text: format!("{word}: {} {}{}", rate(s.amount), s.unit.key(), port(pk)),
        });
    }
    if let Some(points) = def.points {
        let per_min = rates.as_ref().and_then(|r| r.out.get("points").copied());
        makes.push(IoLine {
            what: IoWhat::Research,
            kind: None,
            amount: per_min,
            port: None,
            text: format!("Research points: {}/min, {} for each paper", rate(per_min.unwrap_or(0.0)), js_num(points)),
        });
    }
    if let Some(a) = def.answers {
        makes.push(IoLine::new(
            IoWhat::Ship,
            if a.back > 0.0 {
                format!("Of every {} customers, {} renew and pay and {} write again", js_num(a.batch), js_num(a.renewals), js_num(a.back / 2.0))
            } else {
                format!("Of every {} customers, {} renew and pay", js_num(a.batch), js_num(a.renewals))
            },
        ));
    }
    if let Some(manages) = def.manages {
        makes.push(IoLine::new(
            IoWhat::Nothing,
            format!("Agents within {} cells: {}% faster", manages.reach, js_num(manages.boost * 100.0)),
        ));
    }
    if let Some(labels) = def.labels_training {
        let s = labels / TICKS_PER_SECOND as f64;
        let per = def.input.map(|i| i.per_cycle).unwrap_or(1.0);
        makes.push(IoLine::new(
            IoWhat::Training,
            format!(
                "Preference data: each {} code blocks cut {} s off the running training run",
                js_num(per),
                rate(s)
            ),
        ));
    }
    if let Some(kind) = def.sells {
        makes.push(IoLine {
            what: IoWhat::Ship,
            kind: Some(kind),
            amount: rates.as_ref().and_then(|r| r.out.get(kind.key()).copied()),
            port: None,
            text: format!("{}: sold on the spot, no belt needed", item_words(kind)),
        });
    }
    if def.sink == Some(Sink::Deliver) {
        makes.push(IoLine::new(IoWhat::Nothing, "What the client asked for, counted"));
    }
    if def.sink == Some(Sink::Ship) {
        makes.push(IoLine::new(
            IoWhat::Ship,
            "Shipped products: valuation, and cash for upgrades and the next pitch",
        ));
    }
    if needs.is_empty() {
        needs.push(IoLine::new(IoWhat::Nothing, "Nothing"));
    }
    if makes.is_empty() {
        makes.push(IoLine::new(
            IoWhat::Nothing,
            if def.sink == Some(Sink::Destroy) {
                "Nothing: it destroys what it gets"
            } else {
                "Nothing"
            },
        ));
    }
    BuildingIoView { needs, makes }
}

/// Where the items that pass through a splitter, merger or smart splitter go.
fn routed(m: &MachineEntity) -> Vec<IoLine> {
    let line = |port, text: String| IoLine { port: Some(port), ..IoLine::new(IoWhat::Item, text) };
    if has_filter(m.ty) {
        let chosen = match m.filter {
            Some(kind) => format!("{}: all of them (filter port)", item_words(kind)),
            None => "The kind you choose, if you choose one: all of it (filter port)".to_string(),
        };
        return vec![
            IoLine { kind: m.filter, ..line(PortKind::Filter, chosen) },
            line(PortKind::Out, "Everything else, straight on".into()),
            line(PortKind::Overflow, "What the belt ahead has no room for (overflow port)".into()),
        ];
    }
    let sides = building(m.ty).ports.iter().filter(|p| p.kind == PortKind::Out).count();
    vec![line(
        PortKind::Out,
        if sides > 1 { format!("The same items: to up to {sides} belts, one to each in turn") } else { "The same items: on one belt".into() },
    )]
}

/// One kind a smart splitter can pick.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct FilterOption {
    pub kind: ItemKind,
    pub name: &'static str,
    pub chosen: bool,
}

/// What a smart splitter can pick off its belt, and what it picks now. None for other buildings.
pub fn filter_view(w: &World, id: u32) -> Option<Vec<FilterOption>> {
    let m = machine_of(w, id).filter(|m| has_filter(m.ty))?;
    let option = |kind| FilterOption {
        kind,
        name: item_words(kind),
        chosen: m.filter == Some(kind),
    };
    Some(ItemKind::ALL.into_iter().map(option).collect())
}

/// One of the jobs a building can be set to.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RecipeView {
    pub id: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
    /// what it takes and makes, set to this
    pub io: BuildingIoView,
    /// what comes out of it
    pub makes: Option<ItemKind>,
    pub chosen: bool,
    /// how it opens, while the player can't choose it
    pub locked: Option<String>,
}

/// The recipes of a placed building, or None if it has none to choose from.
pub fn recipes_view(w: &World, id: u32) -> Option<Vec<RecipeView>> {
    let m = machine_of(w, id)?;
    let now = recipe_of(m)?.id;
    let all: Vec<_> = known_recipes(w, m.ty).map(|r| recipe_view(w, m.ty, r, r.id == now)).collect();
    (all.len() > 1).then_some(all)
}

/// The recipes a building type will offer, before it is placed (none for most).
pub fn recipes_of_type(w: &World, ty: MachineType) -> Vec<RecipeView> {
    let all: Vec<_> = known_recipes(w, ty).map(|r| recipe_view(w, ty, r, false)).collect();
    if all.len() > 1 { all } else { vec![] }
}

/// Those that a client could teach and has not are left out: a panel is about what is to come by itself.
pub fn known_recipes(w: &World, ty: MachineType) -> impl Iterator<Item = &'static RecipeDef> + '_ {
    building(ty).recipes.iter().filter(move |r| has_learned(&w.state, ty, r.id))
}

fn recipe_view(w: &World, ty: MachineType, r: &'static RecipeDef, chosen: bool) -> RecipeView {
    let mut m = MachineEntity::stand_in(ty, None);
    m.recipe = Some(r.id.into());
    let io = io_of(&m, src(&w.state));
    RecipeView { id: r.id, name: r.name, summary: r.work.summary, io, makes: r.work.output, chosen, locked: recipe_hint(&w.state, ty, r) }
}

/// The ports the item a splitter, merger or smart splitter holds could leave by have no belt.
fn nowhere_to_go(w: &mut World, id: u32) -> bool {
    let m = machine_of(w, id).unwrap().clone();
    let port = out_port(&m, &m.output);
    !describe_ports(w, &m)
        .iter()
        .any(|p| (p.port.kind == port || port == PortKind::Out && p.port.kind == PortKind::Overflow) && p.connected)
}

/// What a building type needs and makes, before it is placed.
pub fn building_io(ty: MachineType, model: Option<&str>, src: BlueprintSource) -> BuildingIoView {
    let model = model.unwrap_or(STARTING_MODELS[0]);
    let m = MachineEntity::stand_in(ty, is_agent(ty.into()).then(|| model.to_string()));
    io_of(&m, src)
}

/// What a placed building needs and makes (its model, its people).
pub fn machine_io(w: &World, id: u32) -> Option<BuildingIoView> {
    let m = machine_of(w, id)?;
    Some(io_of(m, src(&w.state)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum StatusState {
    Stall(StallReason),
    Live(LiveState),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LiveState {
    Working,
    Slow,
}

impl StatusState {
    pub fn key(self) -> &'static str {
        match self {
            StatusState::Stall(r) => r.key(),
            StatusState::Live(LiveState::Working) => "working",
            StatusState::Live(LiveState::Slow) => "slow",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MachineStatus {
    /// `working` and `slow` are live; the others are stall reasons tracked by the simulation
    pub state: StatusState,
    /// one line for the player: what is wrong and what to do
    pub message: String,
    /// how long it has been in this state, in game seconds (stalls only)
    pub seconds: f64,
    /// a UI should flag it on the map
    pub alert: bool,
}

/// Why a machine is (not) working: the answer to "why is this idle?".
pub fn machine_status(w: &mut World, id: u32) -> Option<MachineStatus> {
    let m = machine_of(w, id)?;
    let ty = m.ty;
    if let Some(stall) = m.stall {
        let ticks = m.stall_ticks.unwrap_or(0);
        // Waiting for a full belt is a splitter's or merger's normal life: what fills it says so.
        let normal = building(ty).routes && !nowhere_to_go(w, id);
        return Some(MachineStatus {
            state: StatusState::Stall(stall),
            message: stall_message(w, id, stall),
            seconds: ticks as f64 / TICKS_PER_SECOND as f64,
            alert: ticks >= stall_alert_ticks(stall) && !normal,
        });
    }
    if let Some(s) = link_status(w, id) {
        return Some(s);
    }
    let Some(m) = machine_of(w, id) else { return None };
    let def = work(m);
    let unset = has_filter(ty) && m.filter.is_none();
    let fed = w.fed(id);
    if fed < 1.0 {
        let mut short = vec![];
        if needs_power(def) && w.ratio_of(id, LineType::PowerLine).unwrap_or(0.0) < 1.0 {
            short.push("power");
        }
        if needs_compute(def) && w.ratio_of(id, LineType::ComputeLine).unwrap_or(0.0) < 1.0 {
            short.push("compute");
        }
        return Some(MachineStatus {
            state: StatusState::Live(LiveState::Slow),
            message: format!(
                "Running at {}%: its network is short of {}.",
                js_num(js_round(fed * 100.0)),
                short.join(" and ")
            ),
            seconds: 0.0,
            alert: false,
        });
    }
    Some(MachineStatus {
        state: StatusState::Live(LiveState::Working),
        message: if unset {
            "No item chosen: everything goes straight on, and by the overflow port what doesn't fit."
        } else if building(ty).sink.is_some() || building(ty).routes {
            "Ready."
        } else {
            "Working."
        }
        .to_string(),
        seconds: 0.0,
        alert: false,
    })
}

/// A riser or trunk line that joins nothing yet, or that holds its network back.
fn link_status(w: &mut World, id: u32) -> Option<MachineStatus> {
    let v = link_view(w, id)?;
    let status = |state, message: String, alert| Some(MachineStatus { state, message, seconds: 0.0, alert });
    if v.unit == Unit::ItemsS {
        return None;
    }
    let what = if v.unit == Unit::MW { "power" } else { "compute" };
    let missing = match (v.connected, v.other_connected) {
        (true, true) => None,
        (false, true) => Some(format!("Not connected: run a {what} line to this end.")),
        (true, false) => Some(format!("Not connected: run a {what} line to its other end, in the {}.", v.other_area.to_lowercase())),
        (false, false) => Some(format!("Not connected: run a {what} line to both ends.")),
    };
    if let Some(message) = missing {
        return status(StatusState::Live(LiveState::Slow), message, false);
    }
    if v.limits {
        let message = format!("Full: its network could use more {what} than the {} {} it carries.", js_num(v.capacity), v.unit.key());
        return status(StatusState::Live(LiveState::Slow), message, false);
    }
    None
}

/// One end of a link: what it carries, where it leads, and whether it holds things back.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkEndView {
    pub name: &'static str,
    /// the machine at the other end, and where it stands
    pub other: u32,
    pub other_area: &'static str,
    pub capacity: f64,
    pub unit: Unit,
    /// a belt or line is plugged into this end, and into the other
    pub connected: bool,
    pub other_connected: bool,
    /// risers and trunk lines: what their network draws now, and whether it is short because of the link
    pub load: f64,
    pub limits: bool,
    /// the next tier, if there is one: its name, $ for the step, and whether it is open
    pub next: Option<LinkUpgrade>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LinkUpgrade {
    pub name: &'static str,
    pub price: f64,
    pub open: bool,
}

pub fn link_unit(l: &LinkDef) -> Unit {
    match l.carries {
        ConnectionType::Belt => Unit::ItemsS,
        ConnectionType::PowerLine => Unit::MW,
        ConnectionType::ComputeLine => Unit::TokS,
    }
}

/// None for anything that is not one end of a link.
pub fn link_view(w: &mut World, id: u32) -> Option<LinkEndView> {
    let m = machine_of(w, id)?.clone();
    let l = building(m.ty).link.as_ref()?;
    let other = machine_of(w, m.peer?)?.clone();
    let t = link_tier(&m)?;
    let plugged = |w: &mut World, m: &MachineEntity| describe_ports(w, m).iter().any(|p| p.connected);
    let kind = match l.carries {
        ConnectionType::Belt => None,
        ConnectionType::PowerLine => Some(LineType::PowerLine),
        ConnectionType::ComputeLine => Some(LineType::ComputeLine),
    };
    let net = kind.and_then(|k| w.network_of(id, k));
    let now = m.tier.unwrap_or(0);
    let priced = if l.entrance { m.ty } else { l.other };
    Some(LinkEndView {
        name: t.name,
        other: other.id,
        other_area: area_at(other.x, other.y).map_or("", |a| a.name),
        capacity: t.capacity,
        unit: link_unit(l),
        connected: plugged(w, &m),
        other_connected: plugged(w, &other),
        load: net.as_ref().map_or(0.0, |n| n.demand.min(n.supply).min(n.capacity)),
        limits: net.as_ref().is_some_and(|n| n.capacity == t.capacity && n.demand > n.capacity && n.supply > n.capacity),
        next: l.tiers.get(now + 1).map(|n| LinkUpgrade {
            name: n.name,
            price: price_of(priced.into(), now + 1) - price_of(priced.into(), now),
            open: tier_open(&w.state, l.carries, now + 1),
        }),
    })
}

/// What jams it is a defective block, and not something that skipped a room.
fn stuck_defective(w: &mut World, m: &MachineEntity) -> bool {
    ports_of(m.ty, m.x, m.y, m.dir).iter().filter(|p| p.kind == PortKind::In).any(|p| {
        matches!(w.entity_at(p.ox, p.oy, Layer::Building), Some(Entity::Belt(b))
            if b.dir == opposite(p.side) && b.item.as_ref().is_some_and(|i| i.refused && i.defective))
    })
}

/// Docs wait on a belt that delivers to this machine, which has no use for them.
fn docs_at_the_door(w: &mut World, id: u32) -> bool {
    let layout = w.layout();
    let def = work(w.state.machine(id).unwrap());
    !accepts_kind(def, ItemKind::Docs)
        && layout.ports(id).iter().filter(|p| p.kind == PortKind::In && w.in_bounds(p.ox, p.oy)).any(|p| {
            let belt = layout.building[w.cell(p.ox, p.oy)];
            w.state.belt(belt).is_some_and(|b| b.dir == opposite(p.side) && b.item.as_ref().is_some_and(|i| i.kind == ItemKind::Docs))
        })
}

fn stall_message(w: &mut World, id: u32, reason: StallReason) -> String {
    let m = machine_of(w, id).unwrap().clone();
    let def = work(&m);
    match reason {
        StallReason::Jammed => {
            if work(&m).refuses_defective && stuck_defective(w, &m) {
                "Jammed: a defective block is stuck at its input. Use Clear jam.".into()
            } else {
                "Jammed: what is stuck at its input has to go through a review room or a demo room first. Use Clear jam.".into()
            }
        }
        StallReason::NoStaff => {
            let from = def.posts.map_or(Level::Junior, |p| p.from);
            let who = if from == Level::Junior { "somebody".to_string() } else { format!("a {} or better", from.def().name.to_lowercase()) };
            format!("Nobody works here: hire {who} in its panel.")
        }
        StallReason::NoPower => if w.network_of(id, LineType::PowerLine).is_some() {
            "No power: its power network has no supply."
        } else {
            "No power: connect a power line to its power port."
        }
        .into(),
        StallReason::NoCompute => if w.network_of(id, LineType::ComputeLine).is_some() {
            "No compute: its compute network has no supply."
        } else {
            "No compute: connect a compute line to its compute port."
        }
        .into(),
        StallReason::Blocked => {
            if def.link.is_some_and(|l| l.entrance) {
                "Full: nothing leaves at the other end. Run a belt from its exit.".into()
            } else if def.routes {
                let port = port_words(out_port(&m, &m.output));
                let kind = m.output.first().map_or("items", |i| kind_names(i.kind));
                if nowhere_to_go(w, id) {
                    format!("Nowhere to send {kind}: run a belt from its {port}.")
                } else {
                    format!("Waiting to send {kind}: every belt on its {port} is full.")
                }
            } else if !m.rejects.is_empty() {
                "Rejects blocked: no free belt on its reject port. Run one to a trash.".into()
            } else if m.passed.as_ref().is_some_and(|p| !p.is_empty()) {
                "Tested code blocked: no free belt on its pass port.".into()
            } else if m.bugs.as_ref().map_or(0, Vec::len) as f64 >= BUGS.storage {
                "Bug storage full: belt the bugs from its bug port into a trash.".into()
            } else {
                "Output blocked: no free belt on its output port.".into()
            }
        }
        StallReason::Starved => {
            if def.labels_training.is_some() && w.state.training.is_none() {
                return "Waiting for a training run: there is nothing to label for.".into();
            }
            if !model_ready(w, def) {
                let model = def.requires_model.unwrap();
                return format!("Waiting for model {model}: start its training run in the Research window.");
            }
            if let Some(a) = def.answers {
                return format!("Waiting for tickets: {} have come in, and it answers {} at a time. They come with every delivery.", js_num(w.state.tickets.floor()), js_num(a.batch));
            }
            if def.input.is_none() {
                return "Waiting for input.".into();
            }
            if docs_at_the_door(w, id) {
                return "Waiting for input: docs are stuck at its input port, and it doesn't take them.".into();
            }
            let short: Vec<&str> = slots_of(def)
                .into_iter()
                .filter(|slot| {
                    let have = m
                        .input
                        .iter()
                        .filter(|i| i.kind == slot.kind || slot.also_accepts.contains(&i.kind))
                        .count();
                    (have as f64) < slot_per_cycle(&m, slot)
                })
                .map(|slot| kind_names(slot.kind))
                .collect();
            format!(
                "Waiting for input: not enough {} arriving.",
                short.join(" and ")
            )
        }
    }
}

// ------------------------------------------------------------------ funding rounds

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RoundStatus {
    Closed,
    Current,
    Locked,
    ComingSoon,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FundingRoundView {
    pub round: &'static str,
    pub status: RoundStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pitch: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requires_model: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requires_product: Option<ProductGoal>,
    pub unlocks: &'static [&'static str],
}

/// Every funding round in order, from the starting garage to the rounds this build doesn't have yet.
pub fn funding_rounds(w: &World) -> Vec<FundingRoundView> {
    let st = &w.state;
    let current = MILESTONES
        .iter()
        .find(|m| !st.milestone_reached(m.index))
        .map(|m| m.index);
    let mut rounds = vec![FundingRoundView {
        round: STARTING_ROUND,
        status: RoundStatus::Closed,
        pitch: None,
        price: None,
        requires_model: None,
        requires_product: None,
        unlocks: &[],
    }];
    for m in MILESTONES {
        let closed = st.milestone_reached(m.index);
        rounds.push(FundingRoundView {
            round: m.round,
            status: if closed {
                RoundStatus::Closed
            } else if Some(m.index) == current {
                RoundStatus::Current
            } else {
                RoundStatus::Locked
            },
            pitch: Some(m.name),
            price: Some(if charges(st) { m.price } else { 0.0 }),
            requires_model: m.requires_model,
            requires_product: m.requires_product.filter(|_| st.campaign),
            unlocks: m.unlocks,
        });
    }
    for round in FUTURE_ROUNDS {
        rounds.push(FundingRoundView {
            round,
            status: RoundStatus::ComingSoon,
            pitch: None,
            price: None,
            requires_model: None,
            requires_product: None,
            unlocks: &[],
        });
    }
    rounds
}

/// The round the company is in: the last one closed, or the garage.
pub fn current_round(w: &World) -> &'static str {
    MILESTONES
        .iter()
        .filter(|m| w.state.milestone_reached(m.index))
        .last()
        .map(|m| m.round)
        .unwrap_or(STARTING_ROUND)
}

// ------------------------------------------------------------------ model designer

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentNumbers {
    pub cycle_ticks: f64,
    pub compute: f64,
    pub power: f64,
    /// items made per minute at full speed
    pub per_minute: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RoleView {
    pub role: AgentRole,
    pub name: &'static str,
    pub now: AgentNumbers,
    pub draft: Option<AgentNumbers>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NamedPiece {
    #[serde(flatten)]
    pub placed: PlacedPiece,
    pub name: &'static str,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PaletteEntry {
    pub piece: PieceType,
    #[serde(flatten)]
    pub def: crate::config::PieceDef,
    pub used: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelDesignerView {
    pub model: ModelId,
    pub unlocked: bool,
    pub width: i32,
    pub height: i32,
    pub pieces: Vec<NamedPiece>,
    pub draft: BlueprintCheck,
    pub changed: bool,
    pub roles: Vec<RoleView>,
    pub failure_rate: f64,
    pub palette: Vec<PaletteEntry>,
}

fn agent_numbers(stats: AgentStats) -> AgentNumbers {
    AgentNumbers {
        cycle_ticks: stats.cycle_ticks,
        compute: stats.compute,
        power: stats.power,
        per_minute: TICKS_PER_MINUTE as f64 / stats.cycle_ticks,
    }
}

/// Everything the model designer shows for `model`: the draft grid, its problems and its effect on agents.
pub fn model_designer(w: &World, model: &str) -> ModelDesignerView {
    let s = src(&w.state);
    let draft_pieces = draft_blueprint(s, model);
    let applied = applied_blueprint(s, model);
    let draft = check_blueprint(&draft_pieces);
    let key = |ps: &[PlacedPiece]| {
        let mut v: Vec<String> = ps
            .iter()
            .map(|p| format!("{}@{},{}", p.piece.key(), p.x, p.y))
            .collect();
        v.sort();
        v.join("|")
    };
    let spec = get_model(model);
    let roles = [AgentRole::Coder, AgentRole::Reviewer]
        .into_iter()
        .map(|role| RoleView {
            role,
            name: building(role.machine()).name,
            now: agent_numbers(with_blueprint(spec.role(role), blueprint_effect(&applied))),
            draft: draft.valid.then(|| {
                agent_numbers(with_blueprint(
                    spec.role(role),
                    blueprint_effect(&draft_pieces),
                ))
            }),
        })
        .collect();
    ModelDesignerView {
        model: model.to_string(),
        unlocked: model_designer_unlocked(&w.state),
        width: BLUEPRINT_WIDTH,
        height: BLUEPRINT_HEIGHT,
        pieces: draft_pieces
            .iter()
            .map(|p| NamedPiece {
                placed: *p,
                name: crate::config::piece(p.piece).name,
            })
            .collect(),
        changed: key(&draft_pieces) != key(&applied),
        draft,
        roles,
        failure_rate: spec.defect_rate,
        palette: PIECES
            .iter()
            .map(|(piece, def)| PaletteEntry {
                piece: *piece,
                def: *def,
                used: draft_pieces.iter().filter(|p| p.piece == *piece).count(),
            })
            .collect(),
    }
}

// ------------------------------------------------------------------ tutorial, narrator and tips

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TutorialView {
    /// 1-based step number, and how many there are
    pub step: usize,
    pub total: usize,
    pub objective: &'static str,
    pub speaker: &'static str,
    pub voice: usize,
    pub narration: &'static str,
    /// what this step added to the toolbar
    pub unlocked: &'static [EntityType],
}

/// The onboarding step to do now, or None once onboarding is finished or skipped.
pub fn tutorial_view(w: &World) -> Option<TutorialView> {
    let t = &w.state.tutorial;
    if t.done {
        return None;
    }
    let def = TUTORIAL.get(t.step)?;
    Some(TutorialView {
        step: t.step + 1,
        total: TUTORIAL.len(),
        objective: def.objective,
        speaker: NARRATOR_VOICES[def.narration.voice],
        voice: def.narration.voice,
        narration: def.narration.text,
        unlocked: def.unlocks,
    })
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TipView {
    /// pass to the dismissTip action
    pub tip: String,
    pub text: &'static str,
    /// the machine it is about
    pub machine: u32,
    pub x: i32,
    pub y: i32,
}

/// The tip to show now: the first machine flagged as stalled for a reason whose tip the player has
/// not dismissed. One at a time, so tips never pile up.
pub fn active_tip(w: &mut World) -> Option<TipView> {
    let ids: Vec<u32> = w
        .state
        .entities
        .values()
        .filter_map(|e| e.as_machine().filter(|m| !building(m.ty).small).map(|m| m.id))
        .collect();
    for id in ids {
        let Some(status) = machine_status(w, id) else {
            continue;
        };
        let StatusState::Stall(reason) = status.state else {
            continue;
        };
        if !status.alert {
            continue;
        }
        let tip = if reason == StallReason::Jammed && fake_green_at_input(w, id) {
            "fake-green".to_string()
        } else {
            reason.key().to_string()
        };
        if w.state.tutorial.tips_seen.contains(&tip) {
            continue;
        }
        let m = w.state.machine(id).unwrap();
        let text = if tip == "fake-green" {
            FAKE_GREEN_TIP
        } else {
            stall_tip(reason)
        };
        return Some(TipView {
            tip,
            text,
            machine: id,
            x: m.x,
            y: m.y,
        });
    }
    None
}

/// Whether a fake-green block (it passed review, yet is defective) is what jams this machine.
pub fn fake_green_at_input(w: &mut World, id: u32) -> bool {
    let m = w.state.machine(id).unwrap();
    let ports = ports_of(m.ty, m.x, m.y, m.dir);
    ports.iter().any(|p| {
        if p.kind != PortKind::In {
            return false;
        }
        matches!(w.entity_at(p.ox, p.oy, Layer::Building), Some(Entity::Belt(b))
            if b.item.as_ref().is_some_and(|i| i.fake_green) && b.dir == opposite(p.side))
    })
}

// ------------------------------------------------------------------ company: valuation, growth, benchmarks

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompanyView {
    pub valuation: f64,
    pub hype_multiple: f64,
    pub feature_value: f64,
}

pub fn company_view(w: &World) -> CompanyView {
    let st = &w.state;
    CompanyView {
        valuation: st.company.valuation,
        hype_multiple: hype_multiple(st),
        feature_value: feature_value(st),
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CashView {
    pub cash: f64,
    pub revenue_per_feature: f64,
    /// $ to start each training run, by research id
    pub research: IndexMap<&'static str, f64>,
}

/// The company's bank account, or None in a sandbox (everything is free there).
pub fn cash_view(w: &World) -> Option<CashView> {
    let st = &w.state;
    if !charges(st) {
        return None;
    }
    Some(CashView {
        cash: st.company.cash,
        revenue_per_feature: feature_value(st) * CASH.revenue_share,
        research: RESEARCH
            .iter()
            .filter(|r| r.after.is_none_or(|m| st.campus && st.model_unlocked(m)))
            .map(|r| (r.id, research_price(r.id)))
            .collect(),
    })
}

/// One kind of product: what it sells for and how many went out.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ProductView {
    pub kind: ItemKind,
    pub name: &'static str,
    /// $ the next one adds to the valuation
    pub value: f64,
    /// $ the next one brings in (None in a sandbox)
    pub revenue: Option<f64>,
    pub shipped: u64,
}

/// Every product the company can make by now, or has shipped.
pub fn products_view(w: &World) -> Vec<ProductView> {
    let st = &w.state;
    let makes = |kind| {
        unlocked_types(st)
            .into_iter()
            .filter_map(EntityType::machine)
            .any(|m| building(m).output == Some(kind) || open_recipes(st, m).any(|r| r.work.output == Some(kind)))
    };
    PRODUCTS
        .iter()
        .map(|p| {
            let value = product_value(st, p.kind);
            ProductView {
                kind: p.kind,
                name: item_words(p.kind),
                value,
                revenue: charges(st).then_some(value * CASH.revenue_share),
                shipped: st.stats.products_of(p.kind),
            }
        })
        .filter(|p| p.shipped > 0 || makes(p.kind))
        .collect()
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GrowthPoint {
    pub minute: f64,
    pub features_per_minute: f64,
    pub valuation: f64,
}

/// The production history as points for a graph, one per sample after the first.
pub fn growth_view(w: &World) -> Vec<GrowthPoint> {
    let h = &w.state.company.history;
    let window = js_round(HISTORY.rate_window_ticks as f64 / h.every as f64).max(1.0) as usize;
    let tpm = TICKS_PER_MINUTE as f64;
    (1..h.shipped.len())
        .map(|i| {
            let from = i.saturating_sub(window);
            GrowthPoint {
                minute: (h.start as f64 + i as f64 * h.every as f64) / tpm,
                features_per_minute: (h.shipped[i] as f64 - h.shipped[from] as f64)
                    / (((i - from) as f64 * h.every as f64) / tpm),
                valuation: h.valuation[i],
            }
        })
        .collect()
}

/// Benchmarks of every closed funding round, oldest first.
pub fn benchmarks(w: &World) -> Vec<Benchmark> {
    w.state.company.benchmarks.clone()
}

// ------------------------------------------------------------------ research: upgrades, pitch, training

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum UpgradeStatus {
    Owned,
    Available,
    Locked,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct UpgradeView {
    pub id: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
    pub price: f64,
    /// research points it takes instead of cash
    #[serde(skip_serializing_if = "Option::is_none")]
    pub points: Option<f64>,
    /// what it is research about
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<&'static str>,
    pub round: String,
    pub status: UpgradeStatus,
    pub affordable: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PitchView {
    pub round: &'static str,
    pub name: &'static str,
    pub price: f64,
    pub requires_model: Option<&'static str>,
    pub model_ready: bool,
    /// products it still wants shipped (campaign games)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub product: Option<ProductProgress>,
    /// everything it asks for is there: it can be bought now
    pub affordable: bool,
    /// the sprint that has to be done first, if any
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locked: Option<String>,
    pub unlocks: &'static [&'static str],
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrainingView {
    pub name: &'static str,
    pub model: &'static str,
    pub progress: f64,
    pub seconds_left: Option<f64>,
}

/// Something to do research about.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SubjectView {
    pub name: &'static str,
    /// how it opens
    pub when: &'static str,
    pub known: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ResearchView {
    pub cash: Option<f64>,
    /// research points to spend (None in a sandbox)
    pub points: Option<f64>,
    /// the subjects of the rounds so far
    pub subjects: Vec<SubjectView>,
    pub upgrades: Vec<UpgradeView>,
    pub pitch: Option<PitchView>,
    pub training: Option<TrainingView>,
}

/// What everybody knows about a model after the IPO, and the building that makes up for it. The quirks of
/// the models before it are for the player to find out.
pub fn known_quirk(model: &str) -> Option<QuirkView> {
    let m = get_model(model);
    let (name, what, recipe) = match m.quirk()? {
        Quirk::Lazy => ("Lazy", format!("leaves {}% of its blocks half finished, with a TODO", js_num(m.todo_rate * 100.0)), "finish"),
        Quirk::Cautious => ("Cautious", format!("refuses {}% of its jobs on data nobody signed for", js_num(m.refusal_rate * 100.0)), "signOff"),
        Quirk::OverEngineer => {
            ("Over-engineer", format!("spends {} times the data and compute, on blocks with {} blocks inside", js_num(m.blocks_inside), js_num(m.blocks_inside)), "simplify")
        }
        Quirk::HacksTheTests | Quirk::Verbose => return None,
    };
    let counter = MachineType::AlignmentOffice;
    let recipe = building(counter).recipes.iter().find(|r| r.id == recipe).expect("a recipe for it").name;
    Some(QuirkView { name, what, counter, recipe })
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct QuirkView {
    pub name: &'static str,
    pub what: String,
    /// the building that makes up for it
    pub counter: MachineType,
    /// set to this
    pub recipe: &'static str,
}

/// The benchmark leaderboard, or None before the IPO.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LeaderboardView {
    /// everybody's best score, the highest first
    pub standings: Vec<Standing>,
    /// our personal bests, the latest first: model, points, and minutes since the IPO
    pub bests: Vec<(String, f64, f64)>,
    /// a better model on its way to a score: how long it has run at full speed and how long it has to, in seconds
    pub trial: Option<(String, u32, u32)>,
}

pub fn leaderboard_view(w: &World) -> Option<LeaderboardView> {
    let board = w.state.company.leaderboard.as_ref()?;
    let public_since = w.state.company.round_start.tick;
    Some(LeaderboardView {
        standings: standings(board),
        bests: board
            .bests
            .iter()
            .rev()
            .map(|b| (b.model.clone(), points_of(&b.model), b.tick.saturating_sub(public_since) as f64 / TICKS_PER_MINUTE as f64))
            .collect(),
        trial: board.trial.as_ref().map(|t| (t.model.clone(), t.seconds, BENCHMARK.hold_seconds)),
    })
}

/// Everything the Research view shows: the upgrade shop, the next pitch, and the training run's progress.
pub fn research_view(w: &mut World) -> ResearchView {
    let st = &w.state;
    let paying = charges(st);
    let cash = paying.then_some(st.company.cash);
    let can_pay = |price: f64| !paying || st.company.cash >= price;
    let round_of = |index: u32| {
        if index == 0 {
            STARTING_ROUND.to_string()
        } else {
            MILESTONES
                .iter()
                .find(|m| m.index == index)
                .map(|m| m.round.to_string())
                .unwrap_or(format!("Round {index}"))
        }
    };
    let upgrades = UPGRADES
        .iter()
        .filter(|u| upgrade_offered(st, u))
        .map(|u| {
            let status = if owns_upgrade(st, u.id) {
                UpgradeStatus::Owned
            } else if upgrade_available(st, u) {
                UpgradeStatus::Available
            } else {
                UpgradeStatus::Locked
            };
            let price = if paying { u.price } else { 0.0 };
            let points = u.research.filter(|_| paying).map(|r| r.points);
            UpgradeView {
                id: u.id,
                name: u.name,
                summary: u.summary,
                price,
                points,
                subject: u.research.map(|r| subject(r.about).name),
                round: round_of(u.requires_milestone),
                status,
                affordable: status == UpgradeStatus::Available && can_pay(price) && points.is_none_or(|p| st.points >= p),
            }
        })
        .collect();
    let pitch = next_pitch(st).map(|next| PitchView {
        round: next.round,
        name: next.name,
        price: if paying { next.price } else { 0.0 },
        requires_model: next.requires_model,
        model_ready: pitch_model_ready(st, next),
        product: pitch_product(st, next),
        locked: opens_when(st, Opens::Pitch),
        affordable: opens_when(st, Opens::Pitch).is_none()
            && pitch_model_ready(st, next)
            && pitch_product(st, next).is_none_or(|p| p.ready)
            && can_pay(if paying { next.price } else { 0.0 }),
        unlocks: next.unlocks,
    });
    let mut training = None;
    if let Some(t) = w.state.training.clone() {
        let r = RESEARCH.iter().find(|x| x.id == t.research).unwrap();
        let ratio = w.compute_network_at(t.x, t.y).map_or(0.0, |n| n.ratio);
        training = Some(TrainingView {
            name: r.name,
            model: r.unlocks_model,
            progress: (t.progress / r.ticks).min(1.0),
            seconds_left: (ratio > 0.0)
                .then(|| (r.ticks - t.progress) / ratio / TICKS_PER_SECOND as f64),
        });
    }
    let st = &w.state;
    let reached = |i: u32| i == 0 || st.milestone_reached(i);
    let subjects = SUBJECTS.iter().filter(|s| reached(s.from_milestone) || known(st, s.about));
    let subjects = subjects.map(|s| SubjectView { name: s.name, when: s.when, known: known(st, s.about) }).collect();
    ResearchView {
        cash,
        points: paying.then_some(st.points),
        subjects,
        upgrades,
        pitch,
        training,
    }
}

/// One cell a building would stand on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct PlacementCell {
    pub x: i32,
    pub y: i32,
    pub free: bool,
}

/// What would happen if `ty` were placed: the build hologram.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PlacementView {
    pub cells: Vec<PlacementCell>,
    /// every reason it can't be built there now, in words; empty when it can
    pub problems: Vec<String>,
}

/// How many agents a manager built with its top-left cell at (x, y) would have around it. None for
/// a building that manages nobody.
pub fn agents_in_reach(w: &World, ty: EntityType, x: i32, y: i32) -> Option<usize> {
    let boss = ty.machine()?;
    let reach = building(boss).manages?.reach;
    let at = (x, y, building(boss).size);
    let agents = w.state.entities.values().filter_map(Entity::as_machine).filter(|m| building(m.ty).agent.is_some());
    Some(agents.filter(|m| in_reach(at, (m.x, m.y, building(m.ty).size), reach)).count())
}

/// Whether `ty` can be built with its top-left cell at (x, y), cell by cell, and why not.
pub fn placement_view(w: &mut World, ty: EntityType, x: i32, y: i32, tier: usize) -> PlacementView {
    let mut problems: Vec<String> = unlock_hint(w, ty).into_iter().collect();
    let layer = Layer::of(ty);
    let size = size_of(ty);
    let mut cells = vec![];
    let mut in_the_way: Vec<&'static str> = vec![];
    let mut refused: Vec<&'static str> = vec![];
    let layout = w.layout();
    for cy in y..y + size {
        for cx in x..x + size {
            let refusal = layout.refusal(ty, cx, cy);
            if let Some(why) = refusal.filter(|why| !refused.contains(why)) {
                refused.push(why);
            }
            let taken = w.id_at(cx, cy, layer);
            if let Some(id) = taken {
                let name = entity_name(w.state.entities[&id].ty());
                if !in_the_way.contains(&name) {
                    in_the_way.push(name);
                }
            }
            cells.push(PlacementCell {
                x: cx,
                y: cy,
                free: refusal.is_none() && taken.is_none(),
            });
        }
    }
    // a link needs room for its other end too
    if let (Some(_), EntityType::Machine(mt)) = (link_of(ty), ty) {
        match partner(mt, x, y) {
            Err(why) if refused.is_empty() => refused.push(why),
            Err(_) => {}
            Ok(there) => {
                let closed = layout.refusal(ty, there.x, there.y).is_some();
                let taken = layout.at(layer, there.x, there.y);
                if closed {
                    refused.push("The other end would stand in an area you don't own yet: buy it in Research");
                } else if taken != 0 {
                    let name = entity_name(w.state.entities[&taken].ty());
                    refused.push("The other end has no room");
                    if !in_the_way.contains(&name) {
                        in_the_way.push(name);
                    }
                }
                cells.push(PlacementCell { x: there.x, y: there.y, free: !closed && taken == 0 });
            }
        }
        if refused.contains(&link_of(ty).unwrap().place_hint) {
            cells.iter_mut().for_each(|c| c.free = false);
        }
    }
    problems.extend(refused.into_iter().map(String::from));
    if !in_the_way.is_empty() {
        problems.push(format!("In the way: {}", in_the_way.join(", ")));
    }
    problems.extend(too_expensive(w, price_at(ty, tier, x, y), (x, y)));
    PlacementView { cells, problems }
}

/// What laying a run of belts or lines would cost, and what stops it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RunView {
    /// $ for all of it (None in a sandbox, where nothing costs money)
    pub price: Option<f64>,
    /// in words; empty when it can be laid
    pub problems: Vec<String>,
}

/// The cost of a run of `cells` new cells of a belt or line at `tier`, and whether it can be paid
/// for now, by the company or by the client whose room `at` is in. Where it can go is `placement_view`'s question, cell by cell.
pub fn run_view(w: &World, ty: EntityType, cells: usize, tier: usize, at: (i32, i32)) -> RunView {
    let mut problems: Vec<String> = unlock_hint(w, ty).into_iter().collect();
    let price = price_at(ty, tier, at.0, at.1) * cells as f64;
    problems.extend(too_expensive(w, price, at));
    RunView {
        price: (charges(&w.state) || in_a_shop(&w.state, at.0, at.1)).then_some(price),
        problems,
    }
}

/// Why the bank, or the client whose room it is, can't pay `price` now, if they can't.
pub(crate) fn too_expensive(w: &World, price: f64, (x, y): (i32, i32)) -> Option<String> {
    if let Some(job) = job_at(x, y).filter(|_| w.state.campus) {
        return over_budget(&w.state, job, price);
    }
    let cash = w.state.company.cash;
    (charges(&w.state) && cash < price).then(|| {
        format!(
            "Not enough cash: it costs {} and you have {}",
            money(price),
            money(cash)
        )
    })
}

/// How a building type the player can't build yet opens, or None if they can build it now.
pub fn unlock_hint(w: &World, ty: EntityType) -> Option<String> {
    let st = &w.state;
    if is_unlocked(st, ty) {
        return None;
    }
    if ty.machine().is_some_and(|m| building(m).small) {
        return Some("For the back room of a shop that hires us".into());
    }
    if st.campaign {
        let needs = required_milestone(ty);
        if needs > 0 && !st.milestone_reached(needs) {
            let round = milestone(needs).map_or("next", |m| m.round);
            return Some(format!("Opens at {round}"));
        }
        let upgrade = ty
            .machine()
            .and_then(|m| building(m).requires_upgrade)
            .filter(|u| !owns_upgrade(st, u))
            .and_then(upgrade_def);
        if let Some(u) = upgrade {
            return Some(format!("Buy {} in Research", u.name));
        }
        if let Some(hint) = ty.machine().and_then(|m| opens_when(st, Opens::Building(m))) {
            return Some(hint);
        }
    }
    Some(
        match TUTORIAL.iter().position(|s| s.unlocks.contains(&ty)) {
            Some(i) => format!("Opens at onboarding step {}", i + 1),
            None => "Opens after the onboarding".into(),
        },
    )
}

/// What dismantling an entity gives back and what goes with it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DismantleView {
    pub name: &'static str,
    /// $ back: all that was paid for it (None in a sandbox, where nothing costs money)
    pub refund: Option<f64>,
    /// items on or inside it, lost with it
    pub items_lost: usize,
}

pub fn dismantle_view(w: &World, id: u32) -> Option<DismantleView> {
    let e = w.state.entities.get(&id)?;
    let items_lost = match e {
        Entity::Belt(b) => b.item.is_some() as usize,
        Entity::Line(_) => 0,
        Entity::Machine(m) => {
            m.input.len()
                + m.working.len()
                + m.output.len()
                + m.rejects.len()
                + m.passed.as_ref().map_or(0, Vec::len)
                + m.bugs.as_ref().map_or(0, Vec::len)
                + held_by_link(w, m)
        }
    };
    // a link goes with its other end
    let paid = e.paid().unwrap_or(0.0) + peer_of(w, id).and_then(|p| w.state.entities[&p].paid()).unwrap_or(0.0);
    Some(DismantleView {
        name: entity_name(e.ty()),
        refund: (charges(&w.state) || in_a_shop(&w.state, e.x(), e.y())).then_some(paid),
        items_lost,
    })
}

/// Items on their way through the link `m` is one end of, and at its other end.
fn held_by_link(w: &World, m: &MachineEntity) -> usize {
    let carrying = |m: &MachineEntity| m.carrying.as_ref().map_or(0, Vec::len);
    let other = m.peer.and_then(|p| w.state.machine(p));
    carrying(m) + other.map_or(0, |o| carrying(o) + o.output.len())
}

/// How far through its cycle a machine is, 0..1 (generators: how much of the piece they burn is
/// used up). None for machines that run no cycle.
pub fn cycle_progress(w: &World, id: u32) -> Option<f64> {
    let m = machine_of(w, id)?;
    let ticks = cycle_ticks(m, src(&w.state));
    if ticks <= 0.0 {
        return None;
    }
    let done = if is_burner(m.ty) {
        if m.burn > 0.0 { ticks - m.burn } else { 0.0 }
    } else {
        m.progress
    };
    Some((done / ticks).clamp(0.0, 1.0))
}

/// Items of one kind held inside a machine.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StockLine {
    pub name: &'static str,
    /// the item, or None for things on their way through a link
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<ItemKind>,
    pub count: usize,
    pub capacity: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StockView {
    /// waiting to be used, one line per input slot
    pub inputs: Vec<StockLine>,
    /// finished, waiting to leave by a belt
    pub outputs: Vec<StockLine>,
}

/// What a machine holds right now, kind by kind.
pub fn stock_view(w: &World, id: u32) -> Option<StockView> {
    let m = machine_of(w, id)?;
    let def = work(m);
    let mut inputs: Vec<StockLine> = slots_of(work(m))
        .into_iter()
        // sinks use up what arrives at once and hold nothing
        .filter(|slot| slot_capacity(m, slot) > 0.0)
        .map(|slot| StockLine {
            name: item_words(slot.kind),
            kind: Some(slot.kind),
            count: m.input.iter().filter(|i| slot_takes(slot, i.kind)).count(),
            capacity: slot_capacity(m, slot),
        })
        .collect();
    if let Some(t) = link_tier(m).filter(|t| t.travel_ticks > 0 && def.link.is_some_and(|l| l.entrance)) {
        inputs.push(StockLine {
            name: "On the way",
            kind: None,
            count: m.carrying.as_ref().map_or(0, Vec::len),
            capacity: (t.travel_ticks / interval(t) + 1) as f64,
        });
    }
    let mut outputs = vec![];
    if let Some(kind) = def.output {
        outputs.push(StockLine {
            name: item_words(kind),
            kind: Some(kind),
            count: m.output.len(),
            capacity: def.storage.unwrap_or(1) as f64,
        });
    }
    if def.tests_code.is_some() {
        outputs.push(StockLine {
            name: item_words(ItemKind::Code),
            kind: Some(ItemKind::Code),
            count: m.passed.as_ref().map_or(0, Vec::len),
            capacity: 1.0,
        });
    }
    if def.writes_code.is_some() || def.answers.is_some() {
        outputs.push(StockLine {
            name: item_words(ItemKind::Bug),
            kind: Some(ItemKind::Bug),
            count: m.bugs.as_ref().map_or(0, Vec::len),
            capacity: BUGS.storage,
        });
    }
    Some(StockView { inputs, outputs })
}

/// The sides that things come onto a belt from, as somebody riding it sees them.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct BeltFeeds {
    pub behind: bool,
    pub left: bool,
    pub right: bool,
}

impl BeltFeeds {
    /// Something moving in direction `way` comes onto a belt that runs in direction `dir`.
    fn add(&mut self, way: Dir, dir: Dir) {
        match (way + 4 - dir) % 4 {
            0 => self.behind = true,
            1 => self.left = true,
            3 => self.right = true,
            _ => {} // head-on: nothing passes
        }
    }
}

/// What feeds the belt on each cell: the belts that run into it and the buildings that put things on it. `laid`
/// are belts about to be laid (or turned): cell and direction.
pub fn belt_feeds(state: &GameState, laid: &[((i32, i32), Dir)]) -> HashMap<(i32, i32), BeltFeeds> {
    let mut belts: HashMap<(i32, i32), Dir> =
        state.entities.values().filter_map(|e| if let Entity::Belt(b) = e { Some(((b.x, b.y), b.dir)) } else { None }).collect();
    belts.extend(laid.iter().copied());
    let mut feeds: HashMap<(i32, i32), BeltFeeds> = belts.keys().map(|&cell| (cell, BeltFeeds::default())).collect();
    let mut onto = |cell: (i32, i32), way: Dir| {
        if let (Some(&dir), Some(f)) = (belts.get(&cell), feeds.get_mut(&cell)) {
            f.add(way, dir);
        }
    };
    for (&(x, y), &dir) in &belts {
        onto((x + DX[dir as usize], y + DY[dir as usize]), dir);
    }
    for m in state.entities.values().filter_map(|e| e.as_machine()) {
        ports_of(m.ty, m.x, m.y, m.dir).iter().filter(|p| p.kind.gives_items()).for_each(|p| onto((p.ox, p.oy), p.side));
    }
    feeds
}
