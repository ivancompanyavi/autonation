//! The game state and the shapes inside it. Plain data: saving is `serde_json::to_string`,
//! loading is `serde_json::from_str` (see `Sim::deserialize`).

use std::collections::BTreeMap;

use indexmap::IndexMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::config::{Finding, Level, ModelId, PieceType, PlacedPiece};

/// 0 = north, 1 = east, 2 = south, 3 = west
pub type Dir = u8;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum ItemKind {
    Coal,
    Data,
    Code,
    Feature,
    AiFeature,
    Integration,
    App,
    EvalReport,
    Platform,
    AgentSuite,
    Company,
    Docs,
    /// what a client asks for
    Request,
    Story,
    DesignedStory,
    /// a designed story that a senior thought about first
    PlannedStory,
    /// a story the client sent back with what they really meant
    CorrectedStory,
    /// a feature its client has seen and said yes to
    AcceptedFeature,
    Paper,
    ReviewedPaper,
    Bug,
    /// shop jobs: somebody who wants to work
    Application,
    /// shop jobs: somewhere they could
    JobCard,
    /// shop jobs: the two put together
    Placement,
}

impl ItemKind {
    /// What moves in the shops of Runway Row (`jobs`), never on the campus.
    pub const PAPERS: [ItemKind; 3] = [ItemKind::Application, ItemKind::JobCard, ItemKind::Placement];

    /// What moves on the campus.
    pub const ALL: [ItemKind; 21] = [
        ItemKind::Coal,
        ItemKind::Data,
        ItemKind::Code,
        ItemKind::Feature,
        ItemKind::AiFeature,
        ItemKind::Integration,
        ItemKind::App,
        ItemKind::EvalReport,
        ItemKind::Platform,
        ItemKind::AgentSuite,
        ItemKind::Company,
        ItemKind::Docs,
        ItemKind::Request,
        ItemKind::Story,
        ItemKind::DesignedStory,
        ItemKind::PlannedStory,
        ItemKind::CorrectedStory,
        ItemKind::AcceptedFeature,
        ItemKind::Paper,
        ItemKind::ReviewedPaper,
        ItemKind::Bug,
    ];

    /// The name used in JSON and as a flow key.
    pub fn key(self) -> &'static str {
        match self {
            ItemKind::Coal => "coal",
            ItemKind::Data => "data",
            ItemKind::Code => "code",
            ItemKind::Feature => "feature",
            ItemKind::AiFeature => "aiFeature",
            ItemKind::Integration => "integration",
            ItemKind::App => "app",
            ItemKind::EvalReport => "evalReport",
            ItemKind::Platform => "platform",
            ItemKind::AgentSuite => "agentSuite",
            ItemKind::Company => "company",
            ItemKind::Docs => "docs",
            ItemKind::Request => "request",
            ItemKind::Story => "story",
            ItemKind::DesignedStory => "designedStory",
            ItemKind::PlannedStory => "plannedStory",
            ItemKind::CorrectedStory => "correctedStory",
            ItemKind::AcceptedFeature => "acceptedFeature",
            ItemKind::Paper => "paper",
            ItemKind::ReviewedPaper => "reviewedPaper",
            ItemKind::Bug => "bug",
            ItemKind::Application => "application",
            ItemKind::JobCard => "jobCard",
            ItemKind::Placement => "placement",
        }
    }

    pub fn from_key(key: &str) -> Option<ItemKind> {
        ItemKind::ALL.into_iter().chain(ItemKind::PAPERS).find(|k| k.key() == key)
    }
}

/// Every building except belts. The order is the order of the BUILDINGS table.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum MachineType {
    CoalMine,
    Generator,
    DataMine,
    Server,
    Coder,
    Reviewer,
    ProductStudio,
    ShipIt,
    Trash,
    Reception,
    ProductOwner,
    Office,
    DesignStudio,
    DemoRoom,
    Lab,
    CopilotDesk,
    SeniorDesk,
    LabelDesk,
    Splitter,
    Merger,
    SmartSplitter,
    AiLab,
    EvalBench,
    Boardroom,
    AlignmentOffice,
    BeltLift,
    BeltLiftExit,
    BeltBridge,
    BeltBridgeExit,
    PowerRiser,
    ComputeRiser,
    PowerTrunk,
    ComputeTrunk,
    Manager,
    TurbineHall,
    GpuHall,
    Swarm,
    WhiteboardRoom,
    SupportDesk,
    SupportChatbot,
    ProductAgent,
    DesignAgent,
    InTray,
    CardWall,
    OutTray,
    PowerStrip,
    Router,
    MatchingDesk,
    ScreeningBot,
    ReferencePhone,
    Shredder,
    SortingTray,
    JoiningTray,
}

impl MachineType {
    pub const ALL: [MachineType; 53] = [
        MachineType::CoalMine,
        MachineType::Generator,
        MachineType::DataMine,
        MachineType::Server,
        MachineType::Coder,
        MachineType::Reviewer,
        MachineType::ProductStudio,
        MachineType::ShipIt,
        MachineType::Trash,
        MachineType::Reception,
        MachineType::ProductOwner,
        MachineType::Office,
        MachineType::DesignStudio,
        MachineType::DemoRoom,
        MachineType::Lab,
        MachineType::CopilotDesk,
        MachineType::SeniorDesk,
        MachineType::LabelDesk,
        MachineType::Splitter,
        MachineType::Merger,
        MachineType::SmartSplitter,
        MachineType::AiLab,
        MachineType::EvalBench,
        MachineType::Boardroom,
        MachineType::AlignmentOffice,
        MachineType::BeltLift,
        MachineType::BeltLiftExit,
        MachineType::BeltBridge,
        MachineType::BeltBridgeExit,
        MachineType::PowerRiser,
        MachineType::ComputeRiser,
        MachineType::PowerTrunk,
        MachineType::ComputeTrunk,
        MachineType::Manager,
        MachineType::TurbineHall,
        MachineType::GpuHall,
        MachineType::Swarm,
        MachineType::WhiteboardRoom,
        MachineType::SupportDesk,
        MachineType::SupportChatbot,
        MachineType::ProductAgent,
        MachineType::DesignAgent,
        MachineType::InTray,
        MachineType::CardWall,
        MachineType::OutTray,
        MachineType::PowerStrip,
        MachineType::Router,
        MachineType::MatchingDesk,
        MachineType::ScreeningBot,
        MachineType::ReferencePhone,
        MachineType::Shredder,
        MachineType::SortingTray,
        MachineType::JoiningTray,
    ];

    pub fn key(self) -> &'static str {
        match self {
            MachineType::CoalMine => "coalMine",
            MachineType::Generator => "generator",
            MachineType::DataMine => "dataMine",
            MachineType::Server => "server",
            MachineType::Coder => "coder",
            MachineType::Reviewer => "reviewer",
            MachineType::ProductStudio => "productStudio",
            MachineType::ShipIt => "shipIt",
            MachineType::Trash => "trash",
            MachineType::Reception => "reception",
            MachineType::ProductOwner => "productOwner",
            MachineType::Office => "office",
            MachineType::DesignStudio => "designStudio",
            MachineType::DemoRoom => "demoRoom",
            MachineType::Lab => "lab",
            MachineType::CopilotDesk => "copilotDesk",
            MachineType::SeniorDesk => "seniorDesk",
            MachineType::LabelDesk => "labelDesk",
            MachineType::Splitter => "splitter",
            MachineType::Merger => "merger",
            MachineType::SmartSplitter => "smartSplitter",
            MachineType::AiLab => "aiLab",
            MachineType::EvalBench => "evalBench",
            MachineType::Boardroom => "boardroom",
            MachineType::AlignmentOffice => "alignmentOffice",
            MachineType::BeltLift => "beltLift",
            MachineType::BeltLiftExit => "beltLiftExit",
            MachineType::BeltBridge => "beltBridge",
            MachineType::BeltBridgeExit => "beltBridgeExit",
            MachineType::PowerRiser => "powerRiser",
            MachineType::ComputeRiser => "computeRiser",
            MachineType::PowerTrunk => "powerTrunk",
            MachineType::ComputeTrunk => "computeTrunk",
            MachineType::Manager => "manager",
            MachineType::TurbineHall => "turbineHall",
            MachineType::GpuHall => "gpuHall",
            MachineType::Swarm => "swarm",
            MachineType::WhiteboardRoom => "whiteboardRoom",
            MachineType::SupportDesk => "supportDesk",
            MachineType::SupportChatbot => "supportChatbot",
            MachineType::ProductAgent => "productAgent",
            MachineType::DesignAgent => "designAgent",
            MachineType::InTray => "inTray",
            MachineType::CardWall => "cardWall",
            MachineType::OutTray => "outTray",
            MachineType::PowerStrip => "powerStrip",
            MachineType::Router => "router",
            MachineType::MatchingDesk => "matchingDesk",
            MachineType::ScreeningBot => "screeningBot",
            MachineType::ReferencePhone => "referencePhone",
            MachineType::Shredder => "shredder",
            MachineType::SortingTray => "sortingTray",
            MachineType::JoiningTray => "joiningTray",
        }
    }

    pub fn from_key(key: &str) -> Option<MachineType> {
        MachineType::ALL.into_iter().find(|t| t.key() == key)
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum LineType {
    PowerLine,
    ComputeLine,
}

impl LineType {
    pub const ALL: [LineType; 2] = [LineType::PowerLine, LineType::ComputeLine];
    pub fn key(self) -> &'static str {
        match self {
            LineType::PowerLine => "powerLine",
            LineType::ComputeLine => "computeLine",
        }
    }
    /// The port kind a machine plugs into this kind of line with.
    pub fn port(self) -> crate::config::PortKind {
        match self {
            LineType::PowerLine => crate::config::PortKind::Power,
            LineType::ComputeLine => crate::config::PortKind::Compute,
        }
    }
    pub fn unit(self) -> crate::config::Unit {
        match self {
            LineType::PowerLine => crate::config::Unit::MW,
            LineType::ComputeLine => crate::config::Unit::TokS,
        }
    }
}

/// Anything that can be placed: a machine, a belt or a line.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum EntityType {
    Machine(MachineType),
    Belt,
    Line(LineType),
}

impl EntityType {
    pub fn key(self) -> &'static str {
        match self {
            EntityType::Machine(m) => m.key(),
            EntityType::Belt => "belt",
            EntityType::Line(l) => l.key(),
        }
    }
    pub fn from_key(key: &str) -> Option<EntityType> {
        match key {
            "belt" => Some(EntityType::Belt),
            "powerLine" => Some(EntityType::Line(LineType::PowerLine)),
            "computeLine" => Some(EntityType::Line(LineType::ComputeLine)),
            _ => MachineType::from_key(key).map(EntityType::Machine),
        }
    }
    pub fn machine(self) -> Option<MachineType> {
        match self {
            EntityType::Machine(m) => Some(m),
            _ => None,
        }
    }
    pub fn line(self) -> Option<LineType> {
        match self {
            EntityType::Line(l) => Some(l),
            _ => None,
        }
    }
    pub fn is_line(self) -> bool {
        matches!(self, EntityType::Line(_))
    }
}

impl From<MachineType> for EntityType {
    fn from(m: MachineType) -> Self {
        EntityType::Machine(m)
    }
}
impl From<LineType> for EntityType {
    fn from(l: LineType) -> Self {
        EntityType::Line(l)
    }
}

impl Serialize for EntityType {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.key())
    }
}
impl<'de> Deserialize<'de> for EntityType {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        EntityType::from_key(&s)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown entity type {s}")))
    }
}

/// The map layer an entity sits on: buildings and belts share one, each line kind has its own.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Layer {
    Building,
    PowerLine,
    ComputeLine,
}

impl Layer {
    pub fn of(t: EntityType) -> Layer {
        match t {
            EntityType::Line(LineType::PowerLine) => Layer::PowerLine,
            EntityType::Line(LineType::ComputeLine) => Layer::ComputeLine,
            _ => Layer::Building,
        }
    }
}
impl From<LineType> for Layer {
    fn from(l: LineType) -> Self {
        match l {
            LineType::PowerLine => Layer::PowerLine,
            LineType::ComputeLine => Layer::ComputeLine,
        }
    }
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: u32,
    pub kind: ItemKind,
    /// code blocks only
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<ModelId>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub defective: bool,
    /// defective but drawn exactly like a good block (hacks-the-tests quirk)
    #[serde(default, skip_serializing_if = "is_false")]
    pub fake_green: bool,
    /// passed a reviewer agent
    #[serde(default, skip_serializing_if = "is_false")]
    pub validated: bool,
    /// set the first time a product studio refuses it
    #[serde(default, skip_serializing_if = "is_false")]
    pub refused: bool,
    /// not what the client asked for, though nothing about it says so: only the client can tell
    #[serde(default, skip_serializing_if = "is_false")]
    pub misread: bool,
    /// what a model's quirk, or the agent that makes up for it, left on it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<Mark>,
    /// applications, and the placements made of them: who it is about
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<Person>,
}

/// Who an application is about. An honest and a fabricated one look the same until somebody checks.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Person {
    /// nobody: a model wrote it (`Item.model` says which)
    #[serde(default, skip_serializing_if = "is_false")]
    pub fabricated: bool,
    /// honest, with something in the CV that a machine finds suspicious
    #[serde(default, skip_serializing_if = "is_false")]
    pub unusual: bool,
    /// which line of the CV gets quoted (into the job's table for that kind of person)
    pub line: usize,
    /// what the last check said
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verdict: Option<Verdict>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Verdict {
    /// a screening bot liked it
    Liked,
    /// a screening bot doubted it, rightly or not
    Doubted,
    /// somebody answered the phone: it is a real person
    Confirmed,
    /// nobody there has ever heard of them
    Unknown,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mark {
    /// a code block left half finished by a lazy model (defective until somebody finishes it)
    Todo,
    /// a code block with more blocks inside, by an over-engineer
    Overbuilt,
    /// data a compliance agent signed for
    Signed,
}

impl Item {
    pub fn new(id: u32, kind: ItemKind) -> Item {
        Item {
            id,
            kind,
            model: None,
            defective: false,
            fake_green: false,
            validated: false,
            refused: false,
            misread: false,
            mark: None,
            person: None,
        }
    }
}

/// Somebody the company hired. Nobody is used up: they work where they were put until they are moved or let go.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Worker {
    pub id: u32,
    pub level: Level,
}

/// Belts carry one item per cell.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BeltEntity {
    pub id: u32,
    #[serde(rename = "type")]
    pub ty: BeltTag,
    pub x: i32,
    pub y: i32,
    pub dir: Dir,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paid: Option<f64>,
    pub tier: usize,
    pub item: Option<Item>,
    /// ticks the current item has spent on this cell
    pub progress: u32,
    /// cumulative items that left this belt cell (for throughput stats)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passed: Option<u64>,
    /// where several belts run into this one: the direction of the one it let in last
    #[serde(default, rename = "lastIn", skip_serializing_if = "Option::is_none")]
    pub last_in: Option<Dir>,
}

/// The `type` of a belt: always "belt".
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum BeltTag {
    #[default]
    #[serde(rename = "belt")]
    Belt,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LineEntity {
    pub id: u32,
    #[serde(rename = "type")]
    pub ty: LineType,
    pub x: i32,
    pub y: i32,
    pub dir: Dir,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paid: Option<f64>,
    pub tier: usize,
}

/// Flow keys are item kinds, plus "reject" for a reviewer's reject output. Counts only grow.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct Flow {
    #[serde(rename = "in")]
    pub inp: IndexMap<String, u64>,
    pub out: IndexMap<String, u64>,
}

/// Why a machine is not working: the answer to "why is this idle?".
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum StallReason {
    #[serde(rename = "jammed")]
    Jammed,
    #[serde(rename = "no-staff")]
    NoStaff,
    #[serde(rename = "no-power")]
    NoPower,
    #[serde(rename = "no-compute")]
    NoCompute,
    #[serde(rename = "blocked")]
    Blocked,
    #[serde(rename = "starved")]
    Starved,
}

impl StallReason {
    pub const ALL: [StallReason; 6] = [
        StallReason::NoStaff,
        StallReason::NoPower,
        StallReason::NoCompute,
        StallReason::Starved,
        StallReason::Blocked,
        StallReason::Jammed,
    ];
    pub fn key(self) -> &'static str {
        match self {
            StallReason::Jammed => "jammed",
            StallReason::NoStaff => "no-staff",
            StallReason::NoPower => "no-power",
            StallReason::NoCompute => "no-compute",
            StallReason::Blocked => "blocked",
            StallReason::Starved => "starved",
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MachineEntity {
    pub id: u32,
    #[serde(rename = "type")]
    pub ty: MachineType,
    pub x: i32,
    pub y: i32,
    /// Output direction; the input side is the opposite side.
    pub dir: Dir,
    /// $ paid for it so far (campaign games): what removing it refunds
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paid: Option<f64>,
    /// agents only
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<ModelId>,
    /// items waiting to be processed
    pub input: Vec<Item>,
    /// finished items waiting to leave by the output side
    pub output: Vec<Item>,
    /// rejects waiting to leave by the reviewer's reject side
    pub rejects: Vec<Item>,
    /// offices: bugs waiting to leave by the bug port (its bug storage)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bugs: Option<Vec<Item>>,
    /// eval benches: tested blocks waiting to leave by the pass port
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passed: Option<Vec<Item>>,
    /// eval benches: blocks tested for the next report
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tested: Option<f64>,
    /// the people hired for its posts
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub staff: Vec<Worker>,
    /// cycle progress in ticks, advanced by the machine's speed
    pub progress: f64,
    pub running: bool,
    /// items consumed by the current cycle
    pub working: Vec<Item>,
    /// generator: ticks of burn left
    pub burn: f64,
    /// round-robin cursor over output belts
    pub rr: usize,
    /// mergers: the input port whose turn it is, counted among its input ports
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<usize>,
    /// smart splitters: the kind that leaves by the filter port (absent: none chosen)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<ItemKind>,
    /// buildings that can do several jobs: the id of the recipe chosen (absent: its first one)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipe: Option<String>,
    /// links: the machine at the other end
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peer: Option<u32>,
    /// links: index into its tiers
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<usize>,
    /// belt lifts and bridges, on the entrance: the items on their way across, first in first out
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carrying: Option<Vec<Carried>>,
    /// true while the product studio refuses a defective block at its input
    pub jammed: bool,
    /// cumulative items taken in and put out, by flow key (for throughput stats)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow: Option<Flow>,
    /// why it is not working right now, if it isn't (set at the end of stage 4)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stall: Option<StallReason>,
    /// consecutive ticks with the same `stall` reason
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stall_ticks: Option<u32>,
    /// in trays: the applications already shuffled, next one last
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deck: Vec<Person>,
    /// checks in a shop: the last person it had something to say about
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_seen: Option<Person>,
}

/// An item on its way through a belt lift or bridge.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Carried {
    pub item: Item,
    /// ticks until it is at the other end
    pub left: u32,
}

impl MachineEntity {
    /// A fresh machine as `place` builds it.
    pub fn new(
        id: u32,
        ty: MachineType,
        x: i32,
        y: i32,
        dir: Dir,
        model: Option<ModelId>,
    ) -> MachineEntity {
        MachineEntity {
            id,
            ty,
            x,
            y,
            dir,
            paid: None,
            model,
            input: vec![],
            output: vec![],
            rejects: vec![],
            bugs: None,
            passed: None,
            tested: None,
            staff: vec![],
            progress: 0.0,
            running: false,
            working: vec![],
            burn: 0.0,
            rr: 0,
            turn: None,
            filter: None,
            recipe: None,
            peer: None,
            tier: None,
            carrying: None,
            jammed: false,
            flow: None,
            stall: None,
            stall_ticks: None,
            deck: vec![],
            last_seen: None,
        }
    }

    /// A stand-in instance, so the per-instance helpers give a type's numbers.
    pub fn stand_in(ty: MachineType, model: Option<ModelId>) -> MachineEntity {
        MachineEntity::new(0, ty, 0, 0, 1, model)
    }
}

/// Anything on the map.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Entity {
    Belt(BeltEntity),
    Line(LineEntity),
    Machine(MachineEntity),
}

impl Entity {
    pub fn id(&self) -> u32 {
        match self {
            Entity::Belt(b) => b.id,
            Entity::Line(l) => l.id,
            Entity::Machine(m) => m.id,
        }
    }
    pub fn ty(&self) -> EntityType {
        match self {
            Entity::Belt(_) => EntityType::Belt,
            Entity::Line(l) => EntityType::Line(l.ty),
            Entity::Machine(m) => EntityType::Machine(m.ty),
        }
    }
    pub fn x(&self) -> i32 {
        match self {
            Entity::Belt(b) => b.x,
            Entity::Line(l) => l.x,
            Entity::Machine(m) => m.x,
        }
    }
    pub fn y(&self) -> i32 {
        match self {
            Entity::Belt(b) => b.y,
            Entity::Line(l) => l.y,
            Entity::Machine(m) => m.y,
        }
    }
    pub fn dir(&self) -> Dir {
        match self {
            Entity::Belt(b) => b.dir,
            Entity::Line(l) => l.dir,
            Entity::Machine(m) => m.dir,
        }
    }
    pub fn paid(&self) -> Option<f64> {
        match self {
            Entity::Belt(b) => b.paid,
            Entity::Line(l) => l.paid,
            Entity::Machine(m) => m.paid,
        }
    }
    pub fn set_paid(&mut self, paid: Option<f64>) {
        match self {
            Entity::Belt(b) => b.paid = paid,
            Entity::Line(l) => l.paid = paid,
            Entity::Machine(m) => m.paid = paid,
        }
    }
    pub fn set_pos(&mut self, x: i32, y: i32) {
        match self {
            Entity::Belt(b) => (b.x, b.y) = (x, y),
            Entity::Line(l) => (l.x, l.y) = (x, y),
            Entity::Machine(m) => (m.x, m.y) = (x, y),
        }
    }
    pub fn set_dir(&mut self, dir: Dir) {
        match self {
            Entity::Belt(b) => b.dir = dir,
            Entity::Line(l) => l.dir = dir,
            Entity::Machine(m) => m.dir = dir,
        }
    }
    pub fn as_machine(&self) -> Option<&MachineEntity> {
        match self {
            Entity::Machine(m) => Some(m),
            _ => None,
        }
    }
    pub fn as_machine_mut(&mut self) -> Option<&mut MachineEntity> {
        match self {
            Entity::Machine(m) => Some(m),
            _ => None,
        }
    }
    pub fn as_belt(&self) -> Option<&BeltEntity> {
        match self {
            Entity::Belt(b) => Some(b),
            _ => None,
        }
    }
    pub fn as_belt_mut(&mut self) -> Option<&mut BeltEntity> {
        match self {
            Entity::Belt(b) => Some(b),
            _ => None,
        }
    }
    pub fn as_line(&self) -> Option<&LineEntity> {
        match self {
            Entity::Line(l) => Some(l),
            _ => None,
        }
    }
}

/// Where in a layer: a building (or belt) or one of the line layers.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RemoveLayer {
    Building,
    PowerLine,
    ComputeLine,
}

impl From<RemoveLayer> for Layer {
    fn from(l: RemoveLayer) -> Self {
        match l {
            RemoveLayer::Building => Layer::Building,
            RemoveLayer::PowerLine => Layer::PowerLine,
            RemoveLayer::ComputeLine => Layer::ComputeLine,
        }
    }
}

/// A player action. Applied at the start of the next tick (or by `apply_pending`).
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ActionKind {
    #[serde(rename_all = "camelCase")]
    Place {
        #[serde(rename = "type")]
        ty: EntityType,
        x: i32,
        y: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dir: Option<Dir>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<ModelId>,
        /// belts and lines: the tier to lay (default 0)
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tier: Option<i64>,
    },
    Remove {
        x: i32,
        y: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        layer: Option<RemoveLayer>,
    },
    Rotate {
        x: i32,
        y: i32,
    },
    SetModel {
        x: i32,
        y: i32,
        model: ModelId,
    },
    Upgrade {
        x: i32,
        y: i32,
    },
    /// Climb one step of the human-to-AI ladder: the next step replaces this building in place.
    Automate {
        x: i32,
        y: i32,
    },
    StartTraining {
        research: String,
        x: i32,
        y: i32,
    },
    /// Buy an upgrade in the Research view.
    Buy {
        upgrade: String,
    },
    /// Buy the next funding round's pitch: it closes the round.
    Pitch,
    /// Say yes to a shop that asked: its back room opens.
    TakeJob {
        job: String,
    },
    /// Sign a shop over once its line does all that was asked.
    HandOver {
        job: String,
    },
    /// Hire somebody at the agency for a free post of the building at (x, y).
    Hire {
        x: i32,
        y: i32,
        level: Level,
    },
    /// Give somebody the company already has a free post in the building at (x, y).
    Assign {
        x: i32,
        y: i32,
        worker: u32,
    },
    /// Take somebody out of their post. They wait until there is another one for them.
    Relieve {
        worker: u32,
    },
    /// Say goodbye to somebody, wherever they are.
    LetGo {
        worker: u32,
    },
    /// Take everything the player built out of a shop's back room.
    ClearRoom {
        job: String,
    },
    ClearJam {
        x: i32,
        y: i32,
    },
    /// Take the order of a client with a name.
    TakeOrder {
        client: String,
    },
    /// Learn one of the recipes of a client whose order is done.
    LearnRecipe {
        client: String,
        recipe: String,
    },
    /// Buy a piece of the founder's gear with stock options.
    BuyGear {
        id: String,
    },
    /// Choose what a building with several recipes makes. What was in it is lost.
    SetRecipe {
        x: i32,
        y: i32,
        recipe: String,
    },
    /// Choose the kind a smart splitter sends to its filter port (absent: none).
    SetFilter {
        x: i32,
        y: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        item: Option<ItemKind>,
    },
    /// Move everything touching the rectangle (x0,y0)-(x1,y1), inclusive, by (dx, dy).
    Move {
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        dx: i32,
        dy: i32,
        /// re-lay belts and lines that cross the selection edge (default true)
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reconnect: Option<bool>,
    },
    /// Revert the last undo step.
    Undo,
    BlueprintPlace {
        model: ModelId,
        piece: PieceType,
        x: i32,
        y: i32,
    },
    BlueprintRemove {
        model: ModelId,
        x: i32,
        y: i32,
    },
    BlueprintApply {
        model: ModelId,
    },
    /// Throw the draft away: it goes back to the applied blueprint.
    BlueprintDiscard {
        model: ModelId,
    },
    /// End the tutorial now: every building unlocks.
    SkipTutorial,
    /// Hide a tip for good (a StallReason, or "fake-green").
    DismissTip {
        tip: String,
    },
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Action {
    #[serde(flatten)]
    pub kind: ActionKind,
    /// Build actions that share a group (e.g. every cell of one belt drag) form one undo step.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<f64>,
}

impl Action {
    pub fn new(kind: ActionKind) -> Action {
        Action { kind, group: None }
    }
    pub fn grouped(kind: ActionKind, group: f64) -> Action {
        Action {
            kind,
            group: Some(group),
        }
    }
    pub fn place(ty: impl Into<EntityType>, x: i32, y: i32, dir: Dir) -> Action {
        Action::new(ActionKind::Place {
            ty: ty.into(),
            x,
            y,
            dir: Some(dir),
            model: None,
            tier: None,
        })
    }
    pub fn place_model(ty: impl Into<EntityType>, x: i32, y: i32, dir: Dir, model: &str) -> Action {
        Action::new(ActionKind::Place {
            ty: ty.into(),
            x,
            y,
            dir: Some(dir),
            model: Some(model.to_string()),
            tier: None,
        })
    }
}

impl From<ActionKind> for Action {
    fn from(kind: ActionKind) -> Self {
        Action::new(kind)
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrainingRun {
    pub research: String,
    /// a compute-line cell or server cell that identifies the chosen compute network
    pub x: i32,
    pub y: i32,
    pub progress: f64,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub produced: IndexMap<String, u64>,
    /// products shipped, of every kind together
    pub shipped: u64,
    /// products shipped, by item kind
    pub products: IndexMap<String, u64>,
    /// products shipped since each model was unlocked
    pub shipped_since: IndexMap<ModelId, u64>,
    pub trashed: u64,
    /// code blocks among them
    #[serde(default)]
    pub scrapped: u64,
    pub rejected: u64,
    pub fake_green_produced: u64,
    pub defective_produced: u64,
    /// Share of recent code written by humans, 0..1 (absent until the first code block).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub human_work: Option<f64>,
    /// pairs of answers ranked at labelling desks
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub labelled: Option<u64>,
    /// features and other products that were not what the client had asked for, and earned half
    #[serde(default)]
    pub misread: u64,
    /// features the client sent back in a demo room
    #[serde(default)]
    pub sent_back: u64,
    /// tickets a support desk or chatbot answered
    #[serde(default)]
    pub answered: u64,
    /// what every type of building has sent on, bugs and rejects aside, by building type
    #[serde(default)]
    pub work: IndexMap<String, u64>,
    /// people let go
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub laid_off: Option<u64>,
    /// jobs a cautious model refused
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusals: Option<u64>,
}

impl Stats {
    pub fn products_of(&self, kind: ItemKind) -> u64 {
        self.products.get(kind.key()).copied().unwrap_or(0)
    }
    pub fn produced_of(&self, kind: ItemKind) -> u64 {
        self.produced.get(kind.key()).copied().unwrap_or(0)
    }
}

/// How a model's agents run (Design doc: "Inside the agent").
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelBlueprint {
    /// what every agent running the model uses
    pub applied: Vec<PlacedPiece>,
    /// the player's edits, not yet applied (absent: same as applied)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft: Option<Vec<PlacedPiece>>,
}

/// Onboarding progress (Design doc: onboarding).
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TutorialState {
    /// index into TUTORIAL of the step to do now
    pub step: usize,
    /// finished or skipped: every building is unlocked
    pub done: bool,
    /// tips the player dismissed
    pub tips_seen: Vec<String>,
    /// one-off narrator lines already said
    pub narrated: Vec<String>,
}

/// A sample series: values at ticks start, start + every, start + 2 * every, ...
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct History {
    pub start: u64,
    pub every: u64,
    /// cumulative features shipped at each sample
    pub shipped: Vec<u64>,
    /// valuation in $ at each sample
    pub valuation: Vec<f64>,
}

/// Counters at the moment a funding round opened, so a benchmark can measure just that round.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundStart {
    pub tick: u64,
    pub shipped: u64,
    /// `stats.products` when the round began
    pub products: IndexMap<String, u64>,
    /// MJ
    pub energy: f64,
    pub code: u64,
    pub defective: u64,
}

/// How well the line ran during one funding round.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Benchmark {
    pub round: String,
    /// game seconds the round took
    pub seconds: f64,
    pub features_per_minute: f64,
    /// MJ of power used per shipped feature
    pub energy_per_feature: f64,
    /// share of code blocks made defective, 0..1
    pub defect_rate: f64,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompanyState {
    /// $
    pub valuation: f64,
    /// $ in the bank (campaign games spend it; a sandbox never does). Never below 0.
    pub cash: f64,
    /// stats.shipped already turned into valuation
    pub shipped_valued: u64,
    /// how many rounds and models valuation has already reacted to
    pub rounds_seen: usize,
    pub models_seen: usize,
    /// MJ of power used so far
    pub energy: f64,
    pub history: History,
    pub round_start: RoundStart,
    /// one per closed round, in order
    pub benchmarks: Vec<Benchmark>,
    /// how the company's models do on the benchmark (after the IPO)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leaderboard: Option<Leaderboard>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Leaderboard {
    /// personal bests, in order
    pub bests: Vec<BestScore>,
    /// a better model that runs at full speed, and the seconds it has done so
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trial: Option<Trial>,
    /// a rival has answered the last personal best
    #[serde(default, skip_serializing_if = "is_false")]
    pub answered: bool,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BestScore {
    pub model: ModelId,
    pub tick: u64,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Trial {
    pub model: ModelId,
    pub seconds: u32,
}

/// A job for one of the shops that the company said yes to.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct JobState {
    /// its line in JOBS
    pub id: String,
    /// the step of the brief it is at, from 0; past the last one the owner can sign
    pub step: usize,
    /// ticks the line has met the step's target
    pub held: u32,
    /// what reached the out tray lately, oldest first
    pub delivered: Vec<Delivered>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub signed: bool,
    /// the best the line has earned so far
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub medal: Option<Medal>,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Delivered {
    pub tick: u64,
    #[serde(default, skip_serializing_if = "is_false")]
    pub bad: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Medal {
    Bronze,
    Silver,
    Gold,
}

/// How far the company is with the sprints of its rounds (the SPRINTS table).
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct SprintState {
    /// ids of the ones that are over
    pub done: Vec<String>,
    /// what the running one had counted when it began
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<u64>,
}

/// An order of a client with a name (the NAMED_CLIENTS table).
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct ClientOrder {
    pub client: String,
    /// what its goal had counted when it was taken, or when something last spoiled it
    pub since: u64,
    /// how often what spoils it had happened by then
    #[serde(default)]
    pub seen: u64,
    pub done: bool,
    /// the recipe that they taught us
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub learned: Option<String>,
}

/// The founder's stock options.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct StockState {
    /// how many have vested in all
    pub earned: u32,
    /// features' worth delivered towards the next one
    pub bar: f64,
    /// ids of the gear they bought
    pub gear: Vec<String>,
}

impl StockState {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// A belt cell on the test map where the next thing turns up as soon as the last one has moved on (`samples.rs`).
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct SampleBelt {
    pub x: i32,
    pub y: i32,
    /// what turns up, in turn
    pub gives: Vec<Sample>,
    /// how many have so far
    #[serde(default)]
    pub given: usize,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Sample {
    pub kind: ItemKind,
    /// code blocks: the model that writes them, with all of its habits
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<ModelId>,
    /// reviewed, or accepted by its client
    #[serde(default, skip_serializing_if = "is_false")]
    pub validated: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub misread: bool,
}

/// The whole game state. Plain JSON.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameState {
    pub version: u32,
    pub tick: u64,
    pub width: i32,
    pub height: i32,
    pub rng: u32,
    pub next_id: u32,
    pub entities: BTreeMap<u32, Entity>,
    pub pending: Vec<Action>,
    pub unlocked_models: Vec<ModelId>,
    pub completed_research: Vec<String>,
    pub training: Option<TrainingRun>,
    pub milestones_reached: Vec<u32>,
    /// upgrades bought in the Research view
    #[serde(default)]
    pub upgrades: Vec<String>,
    /// people without a post, waiting for one
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bench: Vec<Worker>,
    /// how many people were ever hired: the next one's id
    #[serde(default)]
    pub hired: u32,
    /// tickets from customers that nobody has answered yet
    #[serde(default)]
    pub tickets: f64,
    /// research points in hand
    #[serde(default)]
    pub points: f64,
    /// subjects to do research on that the factory has come across
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<Finding>,
    #[serde(default)]
    pub sprints: SprintState,
    /// orders of the clients with a name, in the order they were taken
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub orders: Vec<ClientOrder>,
    /// stock options and what they bought
    #[serde(default, skip_serializing_if = "StockState::is_empty")]
    pub stock: StockState,
    /// blueprints the player has edited, by model; a model missing here runs the default blueprint
    #[serde(default)]
    pub blueprints: IndexMap<ModelId, ModelBlueprint>,
    pub tutorial: TutorialState,
    /// A campaign game: buildings unlock round by round. Absent: a sandbox.
    #[serde(default, skip_serializing_if = "is_false")]
    pub campaign: bool,
    /// Played on the campus: building only inside owned areas. Absent: one open map.
    #[serde(default, skip_serializing_if = "is_false")]
    pub campus: bool,
    /// shops the company works or worked for
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub jobs: Vec<JobState>,
    /// belts on which things keep turning up by themselves (the test map; no player can lay one)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub samples: Vec<SampleBelt>,
    pub stats: Stats,
    pub company: CompanyState,
}

impl GameState {
    pub fn machine(&self, id: u32) -> Option<&MachineEntity> {
        self.entities.get(&id).and_then(Entity::as_machine)
    }
    pub fn machine_mut(&mut self, id: u32) -> Option<&mut MachineEntity> {
        self.entities.get_mut(&id).and_then(Entity::as_machine_mut)
    }
    pub fn belt(&self, id: u32) -> Option<&BeltEntity> {
        self.entities.get(&id).and_then(Entity::as_belt)
    }
    pub fn belt_mut(&mut self, id: u32) -> Option<&mut BeltEntity> {
        self.entities.get_mut(&id).and_then(Entity::as_belt_mut)
    }
    pub fn model_unlocked(&self, model: &str) -> bool {
        self.unlocked_models.iter().any(|m| m == model)
    }
    pub fn milestone_reached(&self, index: u32) -> bool {
        self.milestones_reached.contains(&index)
    }
}

/// Anything that holds blueprints: the game state, or nothing for spec-sheet numbers.
pub type BlueprintSource<'a> = Option<&'a IndexMap<ModelId, ModelBlueprint>>;

/// Convenience to get the blueprint source of a state.
pub fn src(state: &GameState) -> BlueprintSource<'_> {
    Some(&state.blueprints)
}

#[allow(dead_code)]
fn _piece_type_is_used(_: PieceType) {}
