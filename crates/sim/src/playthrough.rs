//! A whole game, step by step, from an empty Garage to the benchmark: what a player buys, builds and hires, in an
//! order in which every sprint opens what the next step needs. Tests play it (`tests/player`), with and without
//! human hands.

use crate::cash::price_of;
use crate::config::{LADDERS, Level, building};
use crate::entities::building_def;
use crate::scenarios::*;
use crate::types::{Action, ActionKind, MachineType};

#[derive(Clone, Debug)]
pub enum Step {
    /// an upgrade, an area or a piece of research
    Buy(&'static str),
    Build(&'static str, Vec<Action>),
    /// somebody of this level gets the post in the building there. Whoever had it goes to the bench, and the bench
    /// goes first
    Post(At, Level),
    /// up the ladder of its job
    Automate(At, MachineType),
    Train(&'static str, At),
    /// wait until this sprint is done
    Sprint(&'static str),
    /// take down everything in an area
    Clear(&'static str),
    /// buy the rest of what the round sells, and the pitch
    CloseRound(u32),
}

/// What actions cost: buildings, belts and people.
pub fn cost(actions: &[Action]) -> f64 {
    let price = |a: &Action| match &a.kind {
        ActionKind::Place { ty, tier, .. } => price_of(*ty, tier.unwrap_or(0) as usize),
        ActionKind::Hire { level, .. } => level.def().price,
        _ => 0.0,
    };
    actions.iter().map(price).sum()
}

/// What automating into `ty` costs.
pub fn automate_price(ty: MachineType) -> f64 {
    LADDERS.iter().flat_map(|l| l.iter()).find(|s| s.ty == ty).and_then(|s| s.price).unwrap_or(building_def(ty).price)
}

/// The steps of each round, in order.
pub fn rounds() -> Vec<Vec<Step>> {
    use Level::*;
    use MachineType as M;
    use Step::*;
    let g = &GARAGE_LINE;
    let garage = || garage_line_actions(&GarageLineOptions::default());
    // the compute network of the app line's server
    let hall = At { x: 53, y: 12 };
    debug_assert!(building(M::Office).posts.is_some());
    vec![
        vec![
            Build("the first line", garage()),
            Sprint("first-client"),
            Build("the research line", research_line_actions(Junior)),
            Sprint("word-of-mouth"),
            Build("a second office", second_office_actions(Junior)),
            Post(g.design_studio, Intermediate),
            Sprint("real-company"),
            CloseRound(1),
        ],
        vec![
            Buy("office-hall"),
            Build("the first server", seed_power_actions()),
            Sprint("lights-on"),
            Build("the AI lab", seed_lab_actions()),
            Post(g.product_owner, Intermediate),
            Post(g.office, Intermediate),
            Post(g.second_office, Intermediate),
            Sprint("sparkles"),
            Build("lines into the Garage", garage_supply_actions()),
            Automate(g.office, M::CopilotDesk),
            Automate(g.second_office, M::CopilotDesk),
            Post(g.design_studio, Senior),
            Sprint("autocomplete"),
            CloseRound(2),
        ],
        vec![
            Build("more power and compute", hall_corner_actions()),
            Build("the review room", garage_review_actions()),
            Automate(g.office, M::Coder),
            Sprint("first-agent"),
            Automate(g.second_office, M::Coder),
            Sprint("something-bigger"),
            Buy("second-floor"),
            Build("the app line", campus_apps_actions()),
            Build("the demo room of the app line", campus_demo_actions()),
            Build("the demo room of the first line", garage_demo_actions()),
            Sprint("show-and-tell"),
            Automate(UPSTAIRS_OFFICE, M::Coder),
            Sprint("nobody-types"),
            Train("2.0", hall),
            CloseRound(3),
        ],
        vec![
            Build("lines to the review room", upstairs_review_supply_actions()),
            Automate(UPSTAIRS_REVIEW, M::Reviewer),
            Sprint("nobody-looks"),
            Buy("annex"),
            Build("the platform line", campus_platforms_actions()),
            Sprint("after-delivery"),
            Build("the support desk", support_actions(Intermediate)),
            Sprint("the-queue"),
            Build("more power and compute", hall_north_actions()),
            Build("lines to the design studios", design_supply_actions()),
            Automate(g.design_studio, M::DesignAgent),
            Automate(UPSTAIRS_DESIGN, M::DesignAgent),
            Automate(GARAGE_REVIEW, M::Reviewer),
            Build("lines to the demo room", demo_supply_actions()),
            Automate(APP_DEMO, M::DemoAgent),
            Automate(GARAGE_DEMO, M::DemoAgent),
            Sprint("no-designers"),
            CloseRound(4),
        ],
        vec![
            Buy("data-center"),
            Train("3.0", hall),
            Sprint("successor"),
            Clear("office-hall"),
            Clear("second-floor"),
            Clear("annex"),
            Build("the company line", campus_company_actions()),
            Build("the first line again", garage_after_hall_actions()),
            Sprint("no-product"),
            Build("the boardroom", boardroom_actions()),
            Build("lines to the product department", product_supply_actions()),
            Automate(g.product_owner, M::ProductAgent),
            Build("lines to the last jobs", last_jobs_actions()),
            Automate(LAB, M::ResearchAgent),
            Sprint("big-room"),
            CloseRound(5),
        ],
    ]
}
