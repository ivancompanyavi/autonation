//! The clients with a name (Design doc, "Clients give choices"): what each orders, what they pay, and the two recipes
//! they know, of which the company learns one. An order asks for a number, for a pace, or for who does the work.

use crate::types::{ItemKind, MachineType};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum OrderGoal {
    /// deliver so many
    Ship { item: ItemKind, count: u64 },
    /// deliver so many (None: any product) within a few minutes, whichever they are
    Rate { item: Option<ItemKind>, count: u64, minutes: u64 },
    /// deliver so many while nobody works where one of these jobs is done
    Without { item: ItemKind, count: u64, people_in: &'static [MachineType] },
    /// so many code blocks that agents wrote through a review
    ReviewAgents { count: u64 },
    /// answer so many tickets
    Answer { count: u64 },
    /// lead the benchmark with this model or a later one
    Lead { from: &'static str },
}

/// Where people make the software, from the request to the review.
pub const PRODUCT_JOBS: &[MachineType] = &[MachineType::ProductOwner, MachineType::DesignStudio, MachineType::Office, MachineType::CopilotDesk, MachineType::SeniorDesk];

/// Every job on the line. By the end of Series C, agents do all of them.
pub const ALL_JOBS: &[MachineType] =
    &[MachineType::ProductOwner, MachineType::DesignStudio, MachineType::Office, MachineType::CopilotDesk, MachineType::SeniorDesk, MachineType::DemoRoom, MachineType::Lab, MachineType::SupportDesk];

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
use OrderGoal::{Answer, Lead, Rate, ReviewAgents, Ship, Without};

pub const NAMED_CLIENTS: &[ClientDef] = &[
    ClientDef {
        id: "hire-and-sons",
        name: "Hire & Sons",
        round: 0,
        goal: Rate { item: Some(K::Feature), count: 8, minutes: 5 },
        asks: "Deliver 8 features within 5 minutes",
        pays: 300.0,
        recipes: [(M::Office, "sharedCode"), (M::DesignStudio, "darkMode")],
        done: "Eight in five minutes! I gave my sons a job like that in spring. They're still talking about how to start.",
    },
    ClientDef {
        id: "daily-grind",
        name: "The Daily Grind",
        round: 1,
        goal: Ship { item: K::AiFeature, count: 40 },
        asks: "Deliver 40 AI features",
        pays: 2_000.0,
        recipes: [(M::ProductOwner, "twoPager"), (M::DesignStudio, "designSystem")],
        done: "The coffee machine makes suggestions now. Most people say no, thank you. They say it to the machine. It's rather sweet.",
    },
    ClientDef {
        id: "sweat-equity",
        name: "Sweat Equity",
        round: 1,
        goal: Rate { item: None, count: 20, minutes: 5 },
        asks: "Deliver 20 products within 5 minutes, whatever they are",
        pays: 1_500.0,
        recipes: [(M::ProductStudio, "leanFeature"), (M::ProductStudio, "bigRelease")],
        done: "Twenty! I was counting. Good work. Now stand up, all of you, and drink some water.",
    },
    ClientDef {
        id: "grandmas-crumbs",
        name: "Grandma's Crumbs",
        round: 2,
        goal: Rate { item: Some(K::App), count: 8, minutes: 5 },
        asks: "Deliver 8 apps within 5 minutes, while they are warm",
        pays: 4_000.0,
        recipes: [(M::AiLab, "leftovers"), (M::ProductStudio, "webhook")],
        done: "All eight, before the bread was out of the oven! I don't know what they do yet, love, but thank you.",
    },
    ClientDef {
        id: "first-savings",
        name: "First Savings & Patience",
        round: 2,
        goal: ReviewAgents { count: 200 },
        asks: "Get 200 code blocks through review, all of them written by agents",
        pays: 5_000.0,
        recipes: [(M::Office, "paperwork"), (M::ProductStudio, "monolith")],
        done: "Two hundred, and nobody had to write any of them. Our director is delighted. I'm to ask you who we ring when something is wrong.",
    },
    ClientDef {
        id: "suds-and-duds",
        name: "Suds & Duds",
        round: 3,
        goal: Answer { count: 500 },
        asks: "Answer 500 tickets",
        pays: 8_000.0,
        recipes: [(M::SupportDesk, "cannedAnswers"), (M::SupportDesk, "anythingElse")],
        done: "I wrote to you about a lost sock and had an answer within a minute. You haven't got it. But somebody answered, darling!",
    },
    ClientDef {
        id: "paws-for-thought",
        name: "Paws for Thought",
        round: 3,
        goal: Without { item: K::Platform, count: 20, people_in: &[M::Office, M::CopilotDesk, M::SeniorDesk] },
        asks: "Deliver 20 platforms with nobody writing or reviewing code",
        pays: 7_000.0,
        recipes: [(M::EvalBench, "shortReport"), (M::ProductStudio, "trustUs")],
        done: "Twenty, and nobody typed any of it? I read your message to the parrot. He said, 'Great question.'",
    },
    ClientDef {
        id: "dog-eared-books",
        name: "Dog-Eared Books",
        round: 4,
        goal: Rate { item: Some(K::AgentSuite), count: 4, minutes: 5 },
        asks: "Deliver 4 agent suites within 5 minutes",
        pays: 20_000.0,
        recipes: [(M::ProductStudio, "thickManual"), (M::Office, "preprint")],
        done: "That was quick. We were still reading the manual of the first one when the fourth arrived.",
    },
    ClientDef {
        id: "accelerator",
        name: "The Accelerator",
        round: 4,
        goal: Without { item: K::Company, count: 2, people_in: PRODUCT_JOBS },
        asks: "Sell 2 companies with nobody at work between the request and the review",
        pays: 20_000.0,
        recipes: [(M::AiLab, "thinWrapper"), (M::Office, "metaAnalysis")],
        done: "Two companies, and nobody works in either of them. When that happens to us, we call it a failure. Would you come and give a talk?",
    },
    ClientDef {
        id: "promptheus",
        name: "Promptheus Labs",
        round: 5,
        goal: Lead { from: "4.0" },
        asks: "Lead the benchmark with model 4.0 or a later one",
        pays: 50_000.0,
        recipes: [(M::AiLab, "distillation"), (M::AiLab, "suiteOfSuites")],
        done: "We asked our own model which one is the best, and it said yours. We asked again, and it apologised, and said yours. Where do we sign?",
    },
];

pub fn client(id: &str) -> Option<&'static ClientDef> {
    NAMED_CLIENTS.iter().find(|c| c.id == id)
}

/// Whether a recipe is one that a client teaches.
pub fn is_taught(ty: MachineType, recipe: &str) -> bool {
    NAMED_CLIENTS.iter().any(|c| c.recipes.contains(&(ty, recipe)))
}
