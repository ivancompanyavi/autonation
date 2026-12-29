//! The build menu: by category, every type that can be built and those that open in this round or the next, what
//! each needs, makes and costs, and how the locked ones open. What comes later stays a surprise.

use autonation_sim::cash::{charges, money};
use autonation_sim::areas::area;
use autonation_sim::config::{ROUTES, building};
use autonation_sim::entities::entity_name;
use autonation_sim::inspect::{BuildingTypeView, describe_building_type, in_sight, recipes_of_type, js_num, rate, unlock_hint};
use autonation_sim::tutorial::all_types;
use autonation_sim::{EntityType, MachineType, src};

use crate::game::{Command, Game};
use crate::hud::{Inspector, Row, Tone, flows, row};
use crate::icons::Icon;
use crate::keys::Bind;
use crate::shop;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Category {
    Logistics,
    Lines,
    /// from what a client asks for to what a client accepts, and what comes back
    Clients,
    Production,
    /// what the rounds after the Garage ask for
    Products,
    Quality,
    PowerAndCompute,
}

impl Category {
    pub const ALL: [Category; 7] = [
        Category::Logistics,
        Category::Lines,
        Category::Clients,
        Category::Production,
        Category::Products,
        Category::Quality,
        Category::PowerAndCompute,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Category::Logistics => "Logistics",
            Category::Lines => "Lines",
            Category::Clients => "Clients and design",
            Category::Production => "Production",
            Category::Products => "Products",
            Category::Quality => "Quality",
            Category::PowerAndCompute => "Power and compute",
        }
    }

    /// Where a type is listed (a new building won't compile until it has a place).
    pub fn of(ty: EntityType) -> Category {
        use MachineType as M;
        match ty {
            EntityType::Belt => Category::Logistics,
            EntityType::Line(_) => Category::Lines,
            EntityType::Machine(m) => match m {
                M::Trash
                | M::Splitter
                | M::Merger
                | M::SmartSplitter
                | M::BeltLift
                | M::BeltLiftExit
                | M::BeltBridge
                | M::BeltBridgeExit
                | M::InTray
                | M::CardWall
                | M::OutTray
                | M::Shredder
                | M::SortingTray
                | M::JoiningTray => Category::Logistics,
                M::PowerRiser | M::ComputeRiser | M::PowerTrunk | M::ComputeTrunk => Category::Lines,
                M::Reception | M::ProductOwner | M::ProductAgent | M::DesignStudio | M::DesignAgent | M::WhiteboardRoom | M::DemoRoom | M::DemoAgent | M::SupportDesk | M::SupportChatbot => Category::Clients,
                M::Office | M::CopilotDesk | M::Coder | M::Swarm | M::Manager | M::Lab | M::ResearchAgent | M::ProductStudio | M::ShipIt | M::MatchingDesk => Category::Production,
                M::AiLab | M::Boardroom => Category::Products,
                M::SeniorDesk | M::Reviewer | M::EvalBench | M::ScreeningBot | M::ReferencePhone => Category::Quality,
                M::CoalMine | M::Generator | M::TurbineHall | M::DataMine | M::Server | M::GpuHall | M::LabelDesk | M::PowerStrip | M::Router => Category::PowerAndCompute,
            },
        }
    }
}

/// Every type in the order the menu lists them. Belts and lines lead their category.
pub fn menu_order() -> Vec<EntityType> {
    let mut all = all_types();
    all.sort_by_key(|ty| (Category::of(*ty), ty.machine().is_some()));
    all
}

#[derive(Clone, Debug, PartialEq)]
pub struct BuildEntry {
    pub ty: EntityType,
    pub name: String,
    /// "$5,000", empty in a sandbox, or how it opens while locked
    pub note: String,
    /// the hotbar key it is on, if any
    pub key: String,
    pub unlocked: bool,
    /// there is cash for one now
    pub affordable: bool,
    pub command: Command,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BuildColumn {
    pub title: String,
    pub entries: Vec<BuildEntry>,
}

/// What a type does, needs, makes and costs.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct BuildCard {
    pub icon: Option<Icon>,
    pub title: String,
    pub summary: String,
    pub needs: Vec<Row>,
    pub makes: Vec<Row>,
    /// (what, how much)
    pub facts: Vec<(String, String)>,
    /// how it opens, while locked
    pub locked: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BuildMenu {
    pub columns: Vec<BuildColumn>,
    /// the card of the type under the pointer
    pub card: BuildCard,
}

pub fn build_menu(g: &mut Game) -> BuildMenu {
    let room = shop::here(g);
    let paying = charges(g.sim.state()) || room.is_some();
    let cash = g.sim.state().company.cash;
    let bar = g.hotbar();
    let mut entries: Vec<BuildEntry> = Vec::new();
    // a shop has its own machines, and they belong nowhere else
    let mut offered = room.map_or_else(menu_order, shop::tools);
    offered.retain(|ty| room.is_some() || in_sight(g.sim.world(), *ty));
    for ty in offered {
        let tier = g.lay_tier(ty).unwrap_or(0);
        let price = autonation_sim::cash::price_of(ty, tier);
        let (price, enough) = room.map_or((price, cash >= price), |r| shop::price(g, r, ty, tier));
        let locked = unlock_hint(g.sim.world(), ty);
        entries.push(BuildEntry {
            ty,
            name: entity_name(ty).to_string(),
            unlocked: locked.is_none(),
            note: locked.unwrap_or_else(|| if paying { money(price) } else { String::new() }),
            key: bar.iter().position(|s| *s == Some(ty)).and_then(Bind::slot).map(|b| g.settings.keys.cap(b)).unwrap_or_default(),
            affordable: !paying || enough,
            command: Command::Hold(ty),
        });
    }
    let columns = Category::ALL
        .into_iter()
        .map(|c| BuildColumn {
            title: c.title().to_string(),
            entries: entries.iter().filter(|e| Category::of(e.ty) == c).cloned().collect(),
        })
        .filter(|c| !c.entries.is_empty())
        .collect();
    let empty = |title: &str| BuildCard { title: title.into(), ..BuildCard::default() };
    let card = match g.hovered.or(g.hand) {
        Some(ty) => card(g, ty),
        None if g.touch => empty("Tap what you want to build"),
        None => empty("Point at a building to see what it does"),
    };
    BuildMenu { columns, card }
}

/// What is still to come is only counted: "3 more later".
pub(crate) fn more_later(n: usize) -> Option<String> {
    (n > 0).then(|| format!("{n} more later"))
}

pub(crate) fn describe(g: &mut Game, ty: EntityType) -> BuildingTypeView {
    let tier = g.lay_tier(ty).unwrap_or(0);
    let model = g.sim.newest_model();
    describe_building_type(ty, Some(&model), src(g.sim.state()), tier)
}

/// What one costs, carries and joins: (what, how much).
pub(crate) fn terms(g: &mut Game, ty: EntityType, v: &BuildingTypeView) -> Vec<(String, String)> {
    let tier = g.lay_tier(ty).unwrap_or(0);
    let mut facts = Vec::new();
    let room = shop::here(g);
    if charges(g.sim.state()) || room.is_some() {
        let price = room.map_or(v.price, |r| shop::price(g, r, ty, tier).0);
        facts.push(("Cost".into(), format!("{}{}", money(price), match ty.machine() {
            Some(m) if building(m).link.is_some() => " a pair",
            Some(_) => "",
            None => " a cell",
        })));
    }
    if let Some(c) = v.carries {
        facts.push(("Carries".into(), format!("{} {}", js_num(c.amount), c.unit.key())));
    }
    if let Some(l) = ty.machine().and_then(|m| building(m).link.as_ref()) {
        let name = |id: &str| area(id).map_or("", |a| a.name);
        for r in ROUTES.iter().filter(|r| l.routes.contains(&r.route)) {
            facts.push(("Joins".into(), format!("{} and {}", name(r.between[0]), name(r.between[1]).to_lowercase())));
        }
    }
    if let Some(m) = ty.machine() {
        let all = recipes_of_type(g.sim.world(), m);
        let mut open: Vec<_> = all.iter().filter(|r| r.locked.is_none()).map(|r| r.name.to_string()).collect();
        open.extend(more_later(all.len() - open.len()));
        if !open.is_empty() {
            facts.push(("Recipes".into(), open.join(", ")));
        }
    }
    facts
}

/// The card of the building in hand, beside the view: what it does, to read before paying for it.
pub(crate) fn in_hand(g: &mut Game, ty: EntityType) -> Inspector {
    let v = describe(g, ty);
    let mut facts = terms(g, ty, &v);
    if let Some(io) = &v.io {
        facts.extend(flows(io, v.supplies));
    }
    facts.extend(v.power.map(|mw| ("Power".into(), format!("{} MW", rate(mw)))));
    facts.extend(v.compute.map(|tok| ("Compute".into(), format!("{} tok/s", rate(tok)))));
    Inspector { icon: Icon::Type(ty), title: v.name.into(), tone: Tone::Plain, status: String::new(), summary: v.summary.into(), facts }
}

fn card(g: &mut Game, ty: EntityType) -> BuildCard {
    let v = describe(g, ty);
    let mut facts = terms(g, ty, &v);
    facts.push(("Size".into(), format!("{0} x {0}", v.size)));
    let (needs, makes) = v.io.as_ref().map(|io| (io.needs.iter().map(row).collect(), io.makes.iter().map(row).collect())).unwrap_or_default();
    BuildCard {
        icon: Some(Icon::Type(ty)),
        title: v.name.to_string(),
        summary: v.summary.to_string(),
        needs,
        makes,
        facts,
        locked: unlock_hint(g.sim.world(), ty).unwrap_or_default(),
    }
}
