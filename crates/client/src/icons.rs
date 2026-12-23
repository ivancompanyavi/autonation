//! Which picture stands for what in the interface. The files are made by `crates/game3d/tools/icons.py`:
//! small renders of the Blender models for buildings and items, and one-colour signs for the rest.

use autonation_sim::config::building;
use autonation_sim::{EntityType, ItemKind, LineType, MachineType};

use crate::models::Look;

/// A one-colour sign, drawn in white so the adapter can tint it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sign {
    Power,
    Compute,
    Cash,
    Valuation,
    People,
    Clock,
    Pitch,
    Locked,
    Done,
    Warning,
    Hand,
    Shipped,
    Model,
    Speech,
}

impl Sign {
    pub const ALL: [Sign; 14] = [
        Sign::Power,
        Sign::Compute,
        Sign::Cash,
        Sign::Valuation,
        Sign::People,
        Sign::Clock,
        Sign::Pitch,
        Sign::Locked,
        Sign::Done,
        Sign::Warning,
        Sign::Hand,
        Sign::Shipped,
        Sign::Model,
        Sign::Speech,
    ];
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Icon {
    /// a building, belt or line
    Type(EntityType),
    Item(ItemKind),
    /// a code block that looks defective
    BadCode,
    Sign(Sign),
}

impl Icon {
    /// Path under the assets folder.
    pub fn file(self) -> &'static str {
        use ItemKind as K;
        use MachineType as M;
        match self {
            Icon::Type(EntityType::Belt) => "icons/belt.png",
            Icon::Type(EntityType::Line(LineType::PowerLine)) => "icons/line_power.png",
            Icon::Type(EntityType::Line(LineType::ComputeLine)) => "icons/line_compute.png",
            Icon::Type(EntityType::Machine(m)) => match m {
                M::CoalMine => "icons/coal_mine.png",
                M::Generator => "icons/generator.png",
                M::DataMine => "icons/data_mine.png",
                M::Server => "icons/server.png",
                M::Coder => "icons/coder.png",
                M::Reviewer => "icons/reviewer.png",
                M::Assembler => "icons/assembler.png",
                M::ShipIt => "icons/ship_it.png",
                M::Trash => "icons/trash.png",
                M::University => "icons/university.png",
                M::ProductOwner => "icons/product_owner.png",
                M::Office => "icons/office.png",
                M::CopilotDesk => "icons/copilot_desk.png",
                M::SeniorDesk => "icons/senior_desk.png",
                M::LabelDesk => "icons/label_desk.png",
                M::BugBash => "icons/bug_bash.png",
                M::Hackathon => "icons/hackathon.png",
                M::CoffeeMachine => "icons/coffee_machine.png",
                M::Splitter => "icons/splitter.png",
                M::Merger => "icons/merger.png",
                M::FilterSplitter => "icons/filter_splitter.png",
                M::OverflowSplitter => "icons/overflow_splitter.png",
                M::Manager => "icons/manager.png",
                M::TurbineHall => "icons/turbine_hall.png",
                M::GpuHall => "icons/gpu_hall.png",
                M::Swarm => "icons/swarm.png",
                M::Finisher => "icons/finisher.png",
                M::ComplianceDesk => "icons/compliance.png",
                M::Simplifier => "icons/simplifier.png",
                M::AiLab => "icons/ai_lab.png",
                M::IntegrationDesk => "icons/integration_desk.png",
                M::AppStudio => "icons/app_studio.png",
                M::EvalBench => "icons/eval_bench.png",
                M::PlatformTeam => "icons/platform_team.png",
                M::FineTuningRig => "icons/fine_tuning_rig.png",
                M::Boardroom => "icons/boardroom.png",
                M::Summarizer => "icons/summarizer.png",
                M::BeltLift => "icons/belt_lift.png",
                M::BeltLiftExit => "icons/belt_lift_exit.png",
                M::BeltBridge => "icons/belt_bridge.png",
                M::BeltBridgeExit => "icons/belt_bridge_exit.png",
                M::PowerRiser => "icons/power_riser.png",
                M::ComputeRiser => "icons/compute_riser.png",
                M::PowerTrunk => "icons/power_trunk.png",
                M::ComputeTrunk => "icons/compute_trunk.png",
                // Stand-ins until the back rooms have models of their own.
                M::InTray | M::CardWall | M::OutTray => "icons/item_story.png",
                M::PowerStrip => "icons/power_riser.png",
                M::Router => "icons/compute_riser.png",
                M::MatchingDesk => "icons/label_desk.png",
                M::ScreeningBot => "icons/reviewer.png",
                M::ReferencePhone => "icons/senior_desk.png",
                M::Shredder => "icons/trash.png",
                M::SortingTray => "icons/splitter.png",
                M::JoiningTray => "icons/merger.png",
            },
            Icon::Item(k) => match k {
                K::Coal => "icons/item_coal.png",
                K::Data => "icons/item_data.png",
                K::Code => "icons/item_code.png",
                K::Feature => "icons/item_feature.png",
                K::AiFeature => "icons/item_ai_feature.png",
                K::Integration => "icons/item_integration.png",
                K::App => "icons/item_app.png",
                K::EvalReport => "icons/item_eval_report.png",
                K::Platform => "icons/item_platform.png",
                K::AgentSuite => "icons/item_agent_suite.png",
                K::Company => "icons/item_company.png",
                K::Docs => "icons/item_docs.png",
                K::Story => "icons/item_story.png",
                K::Coffee => "icons/item_coffee.png",
                K::Junior => "icons/item_junior.png",
                K::Intermediate => "icons/item_intermediate.png",
                K::Senior => "icons/item_senior.png",
                K::Bug => "icons/item_bug.png",
                K::Application | K::JobCard | K::Placement => "icons/item_story.png",
            },
            Icon::BadCode => "icons/item_code_bad.png",
            Icon::Sign(s) => match s {
                Sign::Power => "icons/sign_power.png",
                Sign::Compute => "icons/sign_compute.png",
                Sign::Cash => "icons/sign_cash.png",
                Sign::Valuation => "icons/sign_valuation.png",
                Sign::People => "icons/sign_people.png",
                Sign::Clock => "icons/sign_clock.png",
                Sign::Pitch => "icons/sign_pitch.png",
                Sign::Locked => "icons/sign_locked.png",
                Sign::Done => "icons/sign_done.png",
                Sign::Warning => "icons/sign_warning.png",
                Sign::Hand => "icons/sign_hand.png",
                Sign::Shipped => "icons/sign_shipped.png",
                Sign::Model => "icons/sign_model.png",
                Sign::Speech => "icons/sign_speech.png",
            },
        }
    }

    /// Every icon, for loading them up front.
    pub fn all() -> Vec<Icon> {
        let items = crate::models::ITEM_MODELS.iter().filter_map(|&(k, look)| match look {
            Look::Plain => Some(Icon::Item(k)),
            Look::Bad => Some(Icon::BadCode),
            _ => None,
        });
        let mut menu = crate::build_menu::menu_order();
        menu.retain(|t| !in_a_back_room(*t));
        // the far ends of links are not on the menu, but have a panel
        let ends: Vec<EntityType> = MachineType::ALL.iter().map(|&t| t.into()).filter(|t| !menu.contains(t) && !in_a_back_room(*t)).collect();
        menu.into_iter().chain(ends).map(Icon::Type).chain(items).chain(Sign::ALL.map(Icon::Sign)).collect()
    }
}

/// What stands in the back rooms of shops borrows its pictures so far, so it has none to load.
fn in_a_back_room(t: EntityType) -> bool {
    t.machine().is_some_and(|m| building(m).small)
}
