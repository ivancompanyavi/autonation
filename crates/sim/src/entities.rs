//! Lookups over the BUILDINGS table. Agents take their numbers from their model, so the helpers
//! that need those take the machine instance.

use crate::blueprint::{applied_effect, with_blueprint};
use crate::config::{
    AgentRole, AgentStats, BuildingDef, INPUT_BUFFER_CYCLES, InputSlot, PLANNED, PortKind, STORY_BLOCKS, building, connection, get_model,
};
use crate::types::{
    BlueprintSource, EntityType, Item, ItemKind, LineType, MachineEntity, MachineType,
};

pub const LINE_TYPES: [LineType; 2] = [LineType::PowerLine, LineType::ComputeLine];

pub fn building_def(t: MachineType) -> &'static BuildingDef {
    building(t)
}

/// What a machine does right now: its building, with the numbers of the recipe chosen in it.
pub fn work(m: &MachineEntity) -> &'static BuildingDef {
    let def = building(m.ty);
    match &m.recipe {
        Some(id) => def.recipes.iter().find(|r| r.id == id).map_or(def, |r| &r.work),
        None => def,
    }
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

pub fn needs_power(def: &BuildingDef) -> bool {
    def.power > 0.0 || def.agent.is_some()
}

pub fn needs_compute(def: &BuildingDef) -> bool {
    def.agent.is_some() || def.compute.unwrap_or(0.0) > 0.0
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
pub fn is_extractor(def: &BuildingDef) -> bool {
    def.output.is_some() && def.input.is_none() && def.answers.is_none() && !needs_power(def)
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
        .unwrap_or(work(m).power)
}

pub fn compute_demand(m: &MachineEntity, src: BlueprintSource) -> f64 {
    agent_stats(m, src)
        .map(|s| s.compute)
        .unwrap_or(work(m).compute.unwrap_or(0.0))
}

/// Ticks per cycle at full speed (0 for machines that run no cycle). Whoever works in it makes it faster or slower.
pub fn cycle_ticks(m: &MachineEntity, src: BlueprintSource) -> f64 {
    let def = work(m);
    agent_stats(m, src)
        .map(|s| s.cycle_ticks)
        .unwrap_or(def.cycle_ticks)
}

/// Every kind of input a building takes, one slot per kind (most buildings have one).
pub fn slots_of(def: &'static BuildingDef) -> Vec<&'static InputSlot> {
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

fn is_first_slot(def: &BuildingDef, slot: &InputSlot) -> bool {
    def.input
        .as_ref()
        .is_some_and(|first| std::ptr::eq(first, slot))
}

/// How many items of `slot` one cycle consumes.
pub fn slot_per_cycle(m: &MachineEntity, slot: &InputSlot) -> f64 {
    if building(m.ty).agent == Some(AgentRole::Coder) && is_first_slot(work(m), slot) {
        return get_model(m.model.as_deref().expect("agents run a model"))
            .coder
            .data_per_block
            * team_size(m.ty);
    }
    slot.per_cycle
}

/// How many units of a machine's input slot one item is: a coder agent, which counts in data, writes as many
/// blocks out of a story as an office with a Copilot does, and more out of one that was planned.
pub fn story_parts(m: &MachineEntity, kind: ItemKind) -> f64 {
    if building(m.ty).agent != Some(AgentRole::Coder) || kind == ItemKind::Data {
        return 1.0;
    }
    get_model(m.model.as_deref().expect("agents run a model")).coder.data_per_block * STORY_BLOCKS * planned(kind)
}

/// How many times the usual code comes out of a story.
pub fn planned(story: ItemKind) -> f64 {
    if story == ItemKind::PlannedStory { PLANNED } else { 1.0 }
}

/// How many items of `slot` the input buffer holds.
pub fn slot_capacity(m: &MachineEntity, slot: &InputSlot) -> f64 {
    slot.buffer
        .unwrap_or_else(|| slot_per_cycle(m, slot) * INPUT_BUFFER_CYCLES)
}

/// How many input items one cycle consumes, all slots together.
pub fn input_per_cycle(m: &MachineEntity) -> f64 {
    slots_of(work(m)).iter().map(|s| slot_per_cycle(m, s)).sum()
}

/// How many input items the buffer holds, all slots together.
pub fn input_capacity(m: &MachineEntity) -> f64 {
    slots_of(work(m)).iter().map(|s| slot_capacity(m, s)).sum()
}

/// The item kind a machine takes on its first input slot, or None.
pub fn input_kind(t: EntityType) -> Option<ItemKind> {
    t.machine().and_then(|m| building(m).input.map(|s| s.kind))
}

/// Whether a machine's input ports take items of `kind` into an input slot.
pub fn accepts_kind(def: &'static BuildingDef, kind: ItemKind) -> bool {
    slots_of(def).iter().any(|s| slot_takes(s, kind))
}

/// Whether every input slot has what one cycle needs.
pub fn has_inputs(m: &MachineEntity) -> bool {
    slots_of(work(m)).iter().all(|slot| {
        m.input.iter().filter(|i| slot_takes(slot, i.kind)).count() as f64
            >= slot_per_cycle(m, slot)
    })
}

/// The slot an item belongs in, if any.
pub fn slot_for(def: &'static BuildingDef, kind: ItemKind) -> Option<&'static InputSlot> {
    slots_of(def).into_iter().find(|s| slot_takes(s, kind))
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
        ItemKind::Request => "Client requests",
        ItemKind::Story => "User stories",
        ItemKind::DesignedStory => "Designed stories",
        ItemKind::PlannedStory => "Planned stories",
        ItemKind::AcceptedFeature => "Accepted features",
        ItemKind::Paper => "Research papers",
        ItemKind::ReviewedPaper => "Reviewed papers",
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

/// One of them, inside a sentence: "code block", "company". What isn't counted stays as it is.
pub fn one_inside(k: ItemKind) -> String {
    let words = words_inside(k);
    match words.strip_suffix("ies") {
        Some(stem) => format!("{stem}y"),
        None => words.strip_suffix('s').unwrap_or(&words).to_string(),
    }
}

/// Every type the toolbar can place, in toolbar order.
pub const PLACEABLE: &[EntityType] = &[
    EntityType::Belt,
    EntityType::Machine(MachineType::Reception),
    EntityType::Machine(MachineType::ProductOwner),
    EntityType::Machine(MachineType::DesignStudio),
    EntityType::Machine(MachineType::WhiteboardRoom),
    EntityType::Machine(MachineType::Office),
    EntityType::Machine(MachineType::CopilotDesk),
    EntityType::Machine(MachineType::SeniorDesk),
    EntityType::Machine(MachineType::DemoRoom),
    EntityType::Machine(MachineType::SupportDesk),
    EntityType::Machine(MachineType::Lab),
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
    EntityType::Machine(MachineType::ProductAgent),
    EntityType::Machine(MachineType::DesignAgent),
    EntityType::Machine(MachineType::DemoAgent),
    EntityType::Machine(MachineType::ResearchAgent),
    EntityType::Machine(MachineType::SupportChatbot),
    EntityType::Machine(MachineType::Manager),
    EntityType::Machine(MachineType::ProductStudio),
    EntityType::Machine(MachineType::AiLab),
    EntityType::Machine(MachineType::EvalBench),
    EntityType::Machine(MachineType::Boardroom),
    EntityType::Machine(MachineType::ShipIt),
    EntityType::Machine(MachineType::Trash),
    EntityType::Machine(MachineType::Splitter),
    EntityType::Machine(MachineType::Merger),
    EntityType::Machine(MachineType::SmartSplitter),
    EntityType::Line(LineType::PowerLine),
    EntityType::Line(LineType::ComputeLine),
    EntityType::Machine(MachineType::BeltLift),
    EntityType::Machine(MachineType::PowerRiser),
    EntityType::Machine(MachineType::ComputeRiser),
    EntityType::Machine(MachineType::BeltBridge),
    EntityType::Machine(MachineType::PowerTrunk),
    EntityType::Machine(MachineType::ComputeTrunk),
];
