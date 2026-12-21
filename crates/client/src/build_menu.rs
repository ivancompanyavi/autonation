//! The build menu: every type in the game by category, what each needs, makes and costs, and how
//! the locked ones open.

use autonation_sim::cash::{charges, money};
use autonation_sim::entities::entity_name;
use autonation_sim::inspect::{describe_building_type, js_num, unlock_hint};
use autonation_sim::tutorial::all_types;
use autonation_sim::{EntityType, MachineType, src};

use crate::game::{Command, Game, HOTBAR_SLOTS};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Category {
    Logistics,
    People,
    Production,
    Quality,
    PowerAndCompute,
}

impl Category {
    pub const ALL: [Category; 5] =
        [Category::Logistics, Category::People, Category::Production, Category::Quality, Category::PowerAndCompute];

    pub fn title(self) -> &'static str {
        match self {
            Category::Logistics => "Logistics",
            Category::People => "People",
            Category::Production => "Production",
            Category::Quality => "Quality",
            Category::PowerAndCompute => "Power and compute",
        }
    }

    /// Where a type is listed (a new building won't compile until it has a place).
    pub fn of(ty: EntityType) -> Category {
        use MachineType as M;
        match ty {
            EntityType::Belt | EntityType::Line(_) => Category::Logistics,
            EntityType::Machine(m) => match m {
                M::Trash => Category::Logistics,
                M::University | M::ProductOwner | M::CoffeeMachine | M::Hackathon => Category::People,
                M::Office | M::CopilotDesk | M::Coder | M::Assembler | M::ShipIt => Category::Production,
                M::BugBash | M::SeniorDesk | M::Reviewer => Category::Quality,
                M::CoalMine | M::Generator | M::DataMine | M::Server | M::LabelDesk => Category::PowerAndCompute,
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

#[derive(Clone, Debug, PartialEq)]
pub struct BuildMenu {
    pub columns: Vec<BuildColumn>,
    /// the card of the type under the pointer: name and lines
    pub card: (String, Vec<String>),
    /// how to use the menu
    pub hint: String,
}

pub fn build_menu(g: &mut Game) -> BuildMenu {
    let paying = charges(g.sim.state());
    let cash = g.sim.state().company.cash;
    let bar = g.hotbar();
    let mut entries: Vec<BuildEntry> = Vec::new();
    for ty in menu_order() {
        let tier = g.lay_tier(ty).unwrap_or(0);
        let price = autonation_sim::cash::price_of(ty, tier);
        let locked = unlock_hint(g.sim.world(), ty);
        entries.push(BuildEntry {
            ty,
            name: entity_name(ty).to_string(),
            unlocked: locked.is_none(),
            note: locked.unwrap_or_else(|| if paying { money(price) } else { String::new() }),
            key: bar.iter().position(|s| *s == Some(ty)).map(|i| (i % HOTBAR_SLOTS).to_string()).unwrap_or_default(),
            affordable: !paying || cash >= price,
            command: Command::Hold(ty),
        });
    }
    let columns = Category::ALL
        .into_iter()
        .map(|c| BuildColumn {
            title: c.title().to_string(),
            entries: entries.iter().filter(|e| Category::of(e.ty) == c).cloned().collect(),
        })
        .collect();
    let card = match g.hovered.or(g.hand) {
        Some(ty) => card(g, ty),
        None if g.touch => ("Tap what you want to build".into(), Vec::new()),
        None => ("Point at a building to see what it does".into(), Vec::new()),
    };
    let hint = if g.touch { "Tap one to build it  |  Close" } else { "Click one to build it  |  point at one and press 1-0 to put it on the hotbar  |  Q or Esc closes" };
    BuildMenu { columns, card, hint: hint.into() }
}

/// What a type does, needs, makes and costs.
fn card(g: &mut Game, ty: EntityType) -> (String, Vec<String>) {
    let tier = g.lay_tier(ty).unwrap_or(0);
    let model = g.sim.newest_model();
    let v = describe_building_type(ty, Some(&model), src(g.sim.state()), tier);
    let mut lines = vec![v.summary.to_string()];
    if let Some(io) = &v.io {
        lines.extend(io.needs.iter().map(|l| format!("Needs  {}", l.text)));
        lines.extend(io.makes.iter().map(|l| format!("Makes  {}", l.text)));
    }
    if let Some(c) = v.carries {
        lines.push(format!("Carries {} {}", js_num(c.amount), c.unit.key()));
    }
    let mut last = format!("Size {0} x {0}", v.size);
    if charges(g.sim.state()) {
        last += &format!("   Cost {}{}", money(v.price), if ty.machine().is_some() { "" } else { " a cell" });
    }
    lines.push(last);
    if let Some(why) = unlock_hint(g.sim.world(), ty) {
        lines.push(why);
    }
    (v.name.to_string(), lines)
}
