//! The clients with a name (Design doc, "Clients give choices"): what each orders, what they pay, and the two recipes
//! they know, of which the company learns one. An order asks for a better line and not for a bigger one.

use crate::types::{ItemKind, MachineType};

use super::Unit;

/// What starts an order's count again. Nothing is lost by it but the count.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spoiler {
    Nothing,
    /// an office stands still, full of bugs
    FullOfBugs,
    /// something is delivered that a client didn't ask for
    Misread,
    /// a client sends a feature back from a demo
    SentBack,
    /// a code block goes to the trash
    CodeInTheTrash,
    /// more tickets than this wait for an answer
    Tickets(f64),
    /// more of an item than this lies on the belts
    Lying(ItemKind, usize),
    /// a network has less than it needs
    Shortfall(Unit),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum OrderGoal {
    /// deliver so many (None: any product), without anything spoiling it
    Ship { item: Option<ItemKind>, count: u64, unless: Spoiler },
    /// so many code blocks through a review, without anything spoiling it
    Review { count: u64, unless: Spoiler },
    /// lead the benchmark with this model or a later one
    Lead { from: &'static str },
}

pub struct ClientDef {
    pub id: &'static str,
    pub name: &'static str,
    /// rounds closed before they have heard of us
    pub round: usize,
    pub goal: OrderGoal,
    /// the order in words
    pub asks: &'static str,
    /// $ a minute, from the day the order is done
    pub pays: f64,
    /// what they can teach the company. It learns one, and the next clients know the other one too
    pub recipes: [(MachineType, &'static str); 2],
    /// what they say when it is done
    pub done: &'static str,
}

use ItemKind as K;
use MachineType as M;
use OrderGoal::{Lead, Review, Ship};

pub const NAMED_CLIENTS: &[ClientDef] = &[
    ClientDef {
        id: "hire-and-sons",
        name: "Hire & Sons",
        round: 0,
        goal: Ship { item: Some(K::Feature), count: 10, unless: Spoiler::FullOfBugs },
        asks: "Deliver 10 features without an office ever stopping, full of bugs",
        pays: 300.0,
        recipes: [(M::Office, "crunch"), (M::Office, "pairOfEyes")],
        done: "Ten features and nobody shouted. My sons have never managed ten of anything.",
    },
    ClientDef {
        id: "daily-grind",
        name: "The Daily Grind",
        round: 1,
        goal: Ship { item: Some(K::AiFeature), count: 40, unless: Spoiler::Nothing },
        asks: "Deliver 40 AI features",
        pays: 2_000.0,
        recipes: [(M::ProductOwner, "twoPager"), (M::DesignStudio, "designSystem")],
        done: "The coffee machine makes suggestions now. Nobody takes them, but it seems happier.",
    },
    ClientDef {
        id: "sweat-equity",
        name: "Sweat Equity",
        round: 1,
        goal: Ship { item: None, count: 30, unless: Spoiler::Misread },
        asks: "Deliver 30 products in a row that are what the client asked for",
        pays: 1_500.0,
        recipes: [(M::ProductStudio, "leanFeature"), (M::ProductStudio, "bigRelease")],
        done: "Thirty in a row! That's what I call form. Now do it again with your back straight.",
    },
    ClientDef {
        id: "grandmas-crumbs",
        name: "Grandma's Crumbs",
        round: 2,
        goal: Ship { item: Some(K::App), count: 15, unless: Spoiler::SentBack },
        asks: "Deliver 15 apps without a client sending a feature back from a demo",
        pays: 4_000.0,
        recipes: [(M::SeniorDesk, "bigPullRequest"), (M::Office, "copyPaste")],
        done: "Not one came back. With buns it's the same: if they don't bring it back, they've eaten it.",
    },
    ClientDef {
        id: "first-savings",
        name: "First Savings & Patience",
        round: 2,
        goal: Review { count: 200, unless: Spoiler::CodeInTheTrash },
        asks: "Get 200 code blocks through review and throw none away: what a review sends back can be fixed",
        pays: 5_000.0,
        recipes: [(M::DemoRoom, "demoDay"), (M::ProductStudio, "monolith")],
        done: "Two hundred, and nothing written off. We would like to know how, in writing, in triplicate.",
    },
    ClientDef {
        id: "suds-and-duds",
        name: "Suds & Duds",
        round: 3,
        goal: Ship { item: Some(K::Platform), count: 15, unless: Spoiler::Tickets(100.0) },
        asks: "Deliver 15 platforms and never keep more than 100 tickets waiting",
        pays: 8_000.0,
        recipes: [(M::SupportDesk, "cannedAnswers"), (M::SupportDesk, "escalation")],
        done: "I wrote to you about a sock, and somebody answered. In this street that is a miracle.",
    },
    ClientDef {
        id: "paws-for-thought",
        name: "Paws for Thought",
        round: 3,
        goal: Ship { item: Some(K::Platform), count: 20, unless: Spoiler::Shortfall(Unit::MW) },
        asks: "Deliver 20 platforms with enough power for every building, all the way",
        pays: 7_000.0,
        recipes: [(M::EvalBench, "shortReport"), (M::ProductStudio, "trustUs")],
        done: "The lights never flickered. The hamsters thank you. They used to do it themselves.",
    },
    ClientDef {
        id: "dog-eared-books",
        name: "Dog-Eared Books",
        round: 4,
        goal: Ship { item: Some(K::AgentSuite), count: 8, unless: Spoiler::Lying(K::Docs, 40) },
        asks: "Deliver 8 agent suites with never more than 40 docs lying on the belts",
        pays: 20_000.0,
        recipes: [(M::AlignmentOffice, "executiveSummary"), (M::Office, "preprint")],
        done: "All those words, and you did something with them. I have shelves full that can't say the same.",
    },
    ClientDef {
        id: "accelerator",
        name: "The Accelerator",
        round: 4,
        goal: Ship { item: Some(K::AgentSuite), count: 10, unless: Spoiler::Shortfall(Unit::TokS) },
        asks: "Deliver 10 agent suites with enough compute for every building, all the way",
        pays: 20_000.0,
        recipes: [(M::AiLab, "thinWrapper"), (M::Office, "metaAnalysis")],
        done: "Ten suites and no queue for the servers. We have put you on a slide. It is a very good slide.",
    },
    ClientDef {
        id: "promptheus",
        name: "Promptheus Labs",
        round: 5,
        goal: Lead { from: "4.0" },
        asks: "Lead the benchmark with model 4.0 or a later one",
        pays: 50_000.0,
        recipes: [(M::AiLab, "distillation"), (M::AiLab, "suiteOfSuites")],
        done: "Our model says yours is better. We asked it twice. We would like to buy some of whatever it is.",
    },
];

pub fn client(id: &str) -> Option<&'static ClientDef> {
    NAMED_CLIENTS.iter().find(|c| c.id == id)
}

/// Whether a recipe is one that a client teaches.
pub fn is_taught(ty: MachineType, recipe: &str) -> bool {
    NAMED_CLIENTS.iter().any(|c| c.recipes.contains(&(ty, recipe)))
}
