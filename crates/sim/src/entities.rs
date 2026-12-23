//! Lookups over the BUILDINGS table. Agents take their numbers from their model, so the helpers
//! that need those take the machine instance.

use crate::blueprint::{applied_effect, with_blueprint};
use crate::config::{
    AgentRole, AgentStats, BuildingDef, CrewDef, DEVELOPER_KINDS, DeveloperKind, HUMANS,
    INPUT_BUFFER_CYCLES, InputSlot, PortKind, building, connection, developer, get_model,
};
use crate::grid::js_round;
use crate::types::{
    BlueprintSource, EntityType, Item, ItemKind, LineType, MachineEntity, MachineType,
};

pub const LINE_TYPES: [LineType; 2] = [LineType::PowerLine, LineType::ComputeLine];

pub fn building_def(t: MachineType) -> &'static BuildingDef {
    building(t)
}

pub fn is_agent(t: EntityType) -> bool {
    t.machine().is_some_and(|m| building(m).agent.is_some())
}

/// Display name of any entity type.
pub fn entity_name(t: EntityType) -> &'static str {
    match t {
        EntityType::Machine(m) => building(m).name,
        other => {
            connection(other)
                .expect("belts and lines have a connection def")
                .name
        }
    }
}

pub fn size_of(t: EntityType) -> i32 {
    match t {
        EntityType::Machine(m) => building(m).size,
        _ => 1,
    }
}

pub fn needs_power(t: EntityType) -> bool {
    t.machine()
        .is_some_and(|m| building(m).power > 0.0 || building(m).agent.is_some())
}

pub fn needs_compute(t: EntityType) -> bool {
    t.machine()
        .is_some_and(|m| building(m).agent.is_some() || building(m).compute.unwrap_or(0.0) > 0.0)
}

pub fn is_developer(kind: ItemKind) -> bool {
    DeveloperKind::of(kind).is_some()
}

/// A human job: developers belted in work here a number of cycles each. Agents with an approver
/// take any developer as their approver.
pub fn crew_of(ty: MachineType, approver: bool) -> Option<CrewDef> {
    if let Some(crew) = building(ty).crew {
        return Some(crew);
    }
    approver.then_some(CrewDef {
        accepts: DEVELOPER_KINDS,
        cycles: HUMANS.approver_cycles,
    })
}

pub fn crew_of_m(m: &MachineEntity) -> Option<CrewDef> {
    crew_of(m.ty, m.approver)
}

/// A person works in it: it needs developers belted in as its crew.
pub fn has_human(m: &MachineEntity) -> bool {
    crew_of_m(m).is_some()
}

/// It sends a chosen kind to a port of its own.
pub fn has_filter(t: MachineType) -> bool {
    building(t).ports.iter().any(|p| p.kind == PortKind::Filter)
}

/// It has a port for what its main output can't take.
pub fn has_overflow(t: MachineType) -> bool {
    building(t).ports.iter().any(|p| p.kind == PortKind::Overflow)
}

/// Produces its output with no input and no power: runs in stage 1.
pub fn is_extractor(t: MachineType) -> bool {
    let def = building(t);
    def.output.is_some() && def.input.is_none() && !needs_power(t.into())
}

/// An agent's numbers: its model's spec sheet, changed by the model's applied blueprint.
fn agent_stats(m: &MachineEntity, src: BlueprintSource) -> Option<AgentStats> {
    let role: AgentRole = building(m.ty).agent?;
    let model = m.model.as_deref().expect("agents run a model");
    if role == AgentRole::Screener {
        return Some(get_model(model).role(role)); // the shop runs it as it comes
    }
    let mut stats = with_blueprint(get_model(model).role(role), applied_effect(src, model));
    if let Some(team) = building(m.ty).team {
        stats.compute *= team.draw;
        stats.power *= team.draw;
    }
    Some(stats)
}

/// How many agents work in it: what one cycle takes and makes, in single agents (1 for most buildings).
pub fn team_size(t: MachineType) -> f64 {
    building(t).team.map_or(1.0, |team| team.agents)
}

pub fn power_demand(m: &MachineEntity, src: BlueprintSource) -> f64 {
    agent_stats(m, src)
        .map(|s| s.power)
        .unwrap_or(building(m.ty).power)
}

pub fn compute_demand(m: &MachineEntity, src: BlueprintSource) -> f64 {
    agent_stats(m, src)
        .map(|s| s.compute)
        .unwrap_or(building(m.ty).compute.unwrap_or(0.0))
}

/// The developer an office works with: the one in its current cycle, else the next one waiting,
/// else a junior (what the office is rated at).
pub fn office_developer(m: &MachineEntity) -> DeveloperKind {
    m.working
        .iter()
        .find(|i| is_developer(i.kind))
        .or_else(|| m.input.iter().find(|i| is_developer(i.kind)))
        .and_then(|i| DeveloperKind::of(i.kind))
        .unwrap_or(DeveloperKind::Junior)
}

/// Ticks per cycle at full speed (0 for machines that run no cycle). Offices: by the developer's level.
pub fn cycle_ticks(m: &MachineEntity, src: BlueprintSource) -> f64 {
    let def = building(m.ty);
    if let Some(writes) = def.writes_code {
        return js_round(developer(office_developer(m)).cycle_ticks / writes.speed_factor);
    }
    agent_stats(m, src)
        .map(|s| s.cycle_ticks)
        .unwrap_or(def.cycle_ticks)
}

/// Every kind of input a building takes, one slot per kind (most buildings have one).
pub fn slots_of(t: MachineType) -> Vec<&'static InputSlot> {
    let def = building(t);
    match &def.input {
        Some(first) => std::iter::once(first)
            .chain(def.more_inputs.iter())
            .collect(),
        None => vec![],
    }
}

/// Whether `slot` takes items of `kind`.
pub fn slot_takes(slot: &InputSlot, kind: ItemKind) -> bool {
    slot.kind == kind || slot.also_accepts.contains(&kind)
}

fn is_first_slot(t: MachineType, slot: &InputSlot) -> bool {
    building(t)
        .input
        .as_ref()
        .is_some_and(|first| std::ptr::eq(first, slot))
}

/// How many items of `slot` one cycle consumes.
pub fn slot_per_cycle(m: &MachineEntity, slot: &InputSlot) -> f64 {
    if building(m.ty).agent == Some(AgentRole::Coder) && is_first_slot(m.ty, slot) {
        return get_model(m.model.as_deref().expect("agents run a model"))
            .coder
            .data_per_block
            * team_size(m.ty);
    }
    slot.per_cycle
}

/// How many items of `slot` the input buffer holds.
pub fn slot_capacity(m: &MachineEntity, slot: &InputSlot) -> f64 {
    slot.buffer
        .unwrap_or_else(|| slot_per_cycle(m, slot) * INPUT_BUFFER_CYCLES)
}

/// How many input items one cycle consumes, all slots together.
pub fn input_per_cycle(m: &MachineEntity) -> f64 {
    slots_of(m.ty).iter().map(|s| slot_per_cycle(m, s)).sum()
}

/// How many input items the buffer holds, all slots together.
pub fn input_capacity(m: &MachineEntity) -> f64 {
    slots_of(m.ty).iter().map(|s| slot_capacity(m, s)).sum()
}

/// The item kind a machine takes on its first input slot, or None.
pub fn input_kind(t: EntityType) -> Option<ItemKind> {
    t.machine().and_then(|m| building(m).input.map(|s| s.kind))
}

/// Whether a machine's input ports take items of `kind` into an input slot.
pub fn accepts_kind(t: MachineType, kind: ItemKind) -> bool {
    slots_of(t).iter().any(|s| slot_takes(s, kind))
}

/// Whether every input slot has what one cycle needs.
pub fn has_inputs(m: &MachineEntity) -> bool {
    slots_of(m.ty).iter().all(|slot| {
        m.input.iter().filter(|i| slot_takes(slot, i.kind)).count() as f64
            >= slot_per_cycle(m, slot)
    })
}

/// The slot an item belongs in, if any.
pub fn slot_for(t: MachineType, kind: ItemKind) -> Option<&'static InputSlot> {
    slots_of(t).into_iter().find(|s| slot_takes(s, kind))
}

/// Count items of a kind in a list.
pub fn count_kind(items: &[Item], f: impl Fn(ItemKind) -> bool) -> usize {
    items.iter().filter(|i| f(i.kind)).count()
}

/// What the player calls items of a kind.
pub fn item_words(k: ItemKind) -> &'static str {
    match k {
        ItemKind::Coal => "Coal",
        ItemKind::Data => "Data",
        ItemKind::Code => "Code blocks",
        ItemKind::Feature => "Features",
        ItemKind::AiFeature => "AI features",
        ItemKind::Integration => "Integrations",
        ItemKind::App => "Apps",
        ItemKind::EvalReport => "Eval reports",
        ItemKind::Platform => "Platforms",
        ItemKind::AgentSuite => "Agent suites",
        ItemKind::Company => "Companies",
        ItemKind::Docs => "Docs",
        ItemKind::Story => "User stories",
        ItemKind::Coffee => "Coffee",
        ItemKind::Junior => "Juniors",
        ItemKind::Intermediate => "Intermediates",
        ItemKind::Senior => "Seniors",
        ItemKind::Bug => "Bugs",
        ItemKind::Application => "Applications",
        ItemKind::JobCard => "Job cards",
        ItemKind::Placement => "Placements",
    }
}

/// The same inside a sentence: "code blocks", "AI features".
pub fn words_inside(k: ItemKind) -> String {
    let words = item_words(k);
    if words.starts_with("AI ") {
        words.to_string()
    } else {
        words.to_lowercase()
    }
}

/// Every type the toolbar can place, in toolbar order.
pub const PLACEABLE: &[EntityType] = &[
    EntityType::Belt,
    EntityType::Machine(MachineType::University),
    EntityType::Machine(MachineType::ProductOwner),
    EntityType::Machine(MachineType::Office),
    EntityType::Machine(MachineType::BugBash),
    EntityType::Machine(MachineType::Hackathon),
    EntityType::Machine(MachineType::CoffeeMachine),
    EntityType::Machine(MachineType::CopilotDesk),
    EntityType::Machine(MachineType::SeniorDesk),
    EntityType::Machine(MachineType::LabelDesk),
    EntityType::Machine(MachineType::CoalMine),
    EntityType::Machine(MachineType::Generator),
    EntityType::Machine(MachineType::DataMine),
    EntityType::Machine(MachineType::Server),
    EntityType::Machine(MachineType::TurbineHall),
    EntityType::Machine(MachineType::GpuHall),
    EntityType::Machine(MachineType::Coder),
    EntityType::Machine(MachineType::Swarm),
    EntityType::Machine(MachineType::Reviewer),
    EntityType::Machine(MachineType::Manager),
    EntityType::Machine(MachineType::Assembler),
    EntityType::Machine(MachineType::AiLab),
    EntityType::Machine(MachineType::IntegrationDesk),
    EntityType::Machine(MachineType::AppStudio),
    EntityType::Machine(MachineType::EvalBench),
    EntityType::Machine(MachineType::PlatformTeam),
    EntityType::Machine(MachineType::FineTuningRig),
    EntityType::Machine(MachineType::Boardroom),
    EntityType::Machine(MachineType::Summarizer),
    EntityType::Machine(MachineType::Finisher),
    EntityType::Machine(MachineType::ComplianceDesk),
    EntityType::Machine(MachineType::Simplifier),
    EntityType::Machine(MachineType::ShipIt),
    EntityType::Machine(MachineType::Trash),
    EntityType::Machine(MachineType::Splitter),
    EntityType::Machine(MachineType::Merger),
    EntityType::Machine(MachineType::FilterSplitter),
    EntityType::Machine(MachineType::OverflowSplitter),
    EntityType::Line(LineType::PowerLine),
    EntityType::Line(LineType::ComputeLine),
    EntityType::Machine(MachineType::BeltLift),
    EntityType::Machine(MachineType::PowerRiser),
    EntityType::Machine(MachineType::ComputeRiser),
    EntityType::Machine(MachineType::BeltBridge),
    EntityType::Machine(MachineType::PowerTrunk),
    EntityType::Machine(MachineType::ComputeTrunk),
];
