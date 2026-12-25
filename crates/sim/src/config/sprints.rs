//! The sprints of each round (Design doc, "Sprints open what the line is made of"): what each asks for, and the
//! buildings, recipes and levels it opens. What a round brings by itself, when its pitch is bought, is whatever
//! no sprint opens.

use crate::types::{ItemKind, MachineType};

use super::Level;
use super::clients::ALL_JOBS;

/// What a sprint asks for. Everything is counted from the moment the sprint begins, but for what simply has to
/// be so.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SprintGoal {
    /// products shipped
    Ship { item: ItemKind, count: u64 },
    /// products shipped, with so many of a building at work
    ShipWith { item: ItemKind, count: u64, building: MachineType, at_work: usize },
    /// what buildings of these types have sent on
    Work { by: &'static [MachineType], item: ItemKind, count: u64 },
    /// tickets answered
    Tickets { count: u64 },
    /// tok/s supplied, all networks together
    Compute { tok_s: f64 },
    /// a model trained
    Model { model: &'static str },
    /// a job handed over: agents (or people with AI) have done so much of it, and nobody works any more where it
    /// was done before
    HandOver { by: &'static [MachineType], item: ItemKind, count: u64, nobody_in: &'static [MachineType] },
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Opens {
    Building(MachineType),
    Recipe(MachineType, &'static str),
    Level(Level),
    /// the pitch of the next round
    Pitch,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct SprintDef {
    pub id: &'static str,
    /// rounds closed when it runs (0 = the Garage)
    pub round: usize,
    pub name: &'static str,
    pub goal: SprintGoal,
    /// the goal in words
    pub asks: &'static str,
    pub opens: &'static [Opens],
    /// $ the client pays when it is done
    pub pays: f64,
    /// what the narrator says when it is done
    pub done: &'static str,
}

use ItemKind as K;
use Level as L;
use MachineType as M;
use Opens::{Building as B, Pitch, Recipe as R};

/// From the end of this sprint on, code has to be reviewed before anything is built out of it.
pub const REVIEWS_SINCE: &str = "first-agent";
/// From the end of this sprint on, only what its client has accepted is sold or built upon.
pub const DEMOS_SINCE: &str = "show-and-tell";

/// The sprints, in the order they come. The last one of a round hands a job to AI
/// (from the Seed on: in the Garage there is none) and opens the next pitch.
pub const SPRINTS: &[SprintDef] = &[
    SprintDef {
        id: "first-client",
        round: 0,
        name: "The first client",
        goal: SprintGoal::Ship { item: K::Feature, count: 5 },
        asks: "Ship 5 features",
        opens: &[B(M::Lab), R(M::Office, "researchReview"), R(M::Office, "research")],
        pays: 4_000.0,
        done: "Five features, and the client is still a client. Time to look like a serious company: here is an R&D lab. It writes papers. Two offices turn a paper into a research point, and nobody is quite sure what happens in between.",
    },
    SprintDef {
        id: "word-of-mouth",
        round: 0,
        name: "Word of mouth",
        goal: SprintGoal::Ship { item: K::Feature, count: 15 },
        asks: "Ship 15 features",
        opens: &[Opens::Level(L::Intermediate)],
        pays: 6_000.0,
        done: "The client told another client. Hire & Sons has noticed, and now offers you intermediates: twice as fast as a junior, and they no longer ask where the bathroom is.",
    },
    SprintDef {
        id: "real-company",
        round: 0,
        name: "A real company",
        goal: SprintGoal::ShipWith { item: K::Feature, count: 25, building: M::Office, at_work: 2 },
        asks: "Ship 25 features with two offices writing code",
        opens: &[Opens::Level(L::Senior), Pitch],
        pays: 10_000.0,
        done: "Two offices. You have departments now, and they already dislike each other. The agency offers seniors, and there are investors at the door: the Seed pitch is for sale in Research. Take a photo of the team. It is the last round that people do by themselves.",
    },
    SprintDef {
        id: "lights-on",
        round: 1,
        name: "Lights on",
        goal: SprintGoal::Compute { tok_s: 30.0 },
        asks: "Supply 30 tok/s of compute",
        opens: &[B(M::AiLab), B(M::Splitter), B(M::Merger)],
        pays: 20_000.0,
        done: "It is warm in here. I like it. There is compute now, and the investors ask where the AI is. They mean in the product. Build an AI lab. It puts AI into any feature, mostly by adding a sparkle to it.",
    },
    SprintDef {
        id: "sparkles",
        round: 1,
        name: "Sparkles",
        goal: SprintGoal::Ship { item: K::AiFeature, count: 60 },
        asks: "Ship 60 AI features",
        opens: &[B(M::CopilotDesk)],
        pays: 60_000.0,
        done: "Sixty features with a sparkle on them. So there is AI in the product. Now the office: your offices can have a Copilot. Automate one in its panel. It writes twice as much, and the person inside keeps their chair. I asked.",
    },
    SprintDef {
        id: "autocomplete",
        round: 1,
        name: "Press Tab",
        goal: SprintGoal::HandOver { by: &[M::CopilotDesk], item: K::Code, count: 300, nobody_in: &[M::Office] },
        asks: "Write 300 code blocks in Copilot offices, with nobody left who writes code by hand",
        opens: &[Pitch],
        pays: 90_000.0,
        done: "Nobody here has written a line by themselves for a while. They press Tab. Some of them press it very well. The Series A pitch is open: whoever presses Tab next won't need a chair.",
    },
    SprintDef {
        id: "first-agent",
        round: 2,
        name: "The first agent",
        goal: SprintGoal::Work { by: &[M::Coder], item: K::Code, count: 100 },
        asks: "Write 100 code blocks in coder pods",
        opens: &[B(M::SmartSplitter)],
        pays: 150_000.0,
        done: "A hundred blocks and not one coffee break. From now on a product studio only takes code that has been reviewed, whoever wrote it. It is a new policy. People feel better when somebody reads things.",
    },
    SprintDef {
        id: "something-bigger",
        round: 2,
        name: "Something bigger",
        goal: SprintGoal::Work { by: &[M::SeniorDesk, M::Reviewer], item: K::Code, count: 300 },
        asks: "Get 300 code blocks through review",
        opens: &[R(M::ProductStudio, "integration"), R(M::ProductStudio, "app"), B(M::DemoRoom), B(M::BeltLift), B(M::PowerRiser), B(M::ComputeRiser)],
        pays: 250_000.0,
        done: "The board wants apps. An app is three AI features, one integration and an icon with rounded corners. The product studio has recipes for both, and there are lifts for whoever runs out of floor. One more thing: clients would like to see a feature before they pay for it. Extraordinary. Build a demo room for them. After this sprint, nothing they have not accepted there is sold or built upon.",
    },
    SprintDef {
        id: "show-and-tell",
        round: 2,
        name: "Show and tell",
        goal: SprintGoal::Ship { item: K::App, count: 20 },
        asks: "Ship 20 apps",
        opens: &[Opens::Level(L::Staff)],
        pays: 500_000.0,
        done: "Twenty apps. From now on, only what a client has accepted in a demo room can be sold or built upon. They like to nod at things. The agency has staff engineers now. They are twice as fast as anybody, and wonder what they are for.",
    },
    SprintDef {
        id: "nobody-types",
        round: 2,
        name: "Nobody types",
        goal: SprintGoal::HandOver { by: &[M::Coder], item: K::Code, count: 400, nobody_in: &[M::Office, M::CopilotDesk] },
        asks: "Write 400 code blocks in coder pods, with nobody left in an office that writes code",
        opens: &[Pitch],
        pays: 600_000.0,
        done: "Listen: no keyboards. Agents write all of the code now. That was the first whole job, and everybody was very mature about it. The Series B pitch is open.",
    },
    SprintDef {
        id: "nobody-looks",
        round: 3,
        name: "Nobody looks",
        goal: SprintGoal::Work { by: &[M::Reviewer], item: K::Code, count: 200 },
        asks: "Get 200 code blocks through reviewer pods",
        opens: &[R(M::ProductStudio, "platform"), B(M::Manager)],
        pays: 800_000.0,
        done: "Agents write it, agents read it, and everybody agrees. Stop selling apps one by one: two apps with one login are a platform. And give the agents a manager. They have been asking each other for one.",
    },
    SprintDef {
        id: "after-delivery",
        round: 3,
        name: "After delivery",
        goal: SprintGoal::Ship { item: K::Platform, count: 20 },
        asks: "Ship 20 platforms",
        opens: &[B(M::SupportDesk)],
        pays: 1_500_000.0,
        done: "It turns out customers keep using what they bought, and then they write to us. Build a support desk. Of ten who write, six renew and one has an idea. The other three just wanted to talk.",
    },
    SprintDef {
        id: "the-queue",
        round: 3,
        name: "The queue",
        goal: SprintGoal::Tickets { count: 600 },
        asks: "Answer 600 tickets",
        opens: &[B(M::DesignAgent), B(M::DemoAgent)],
        pays: 2_000_000.0,
        done: "Most of the tickets say the screens are confusing. An agent can design them in no time: they all look the same, so whoever has learned one has learned them all. Another can give the demos. Automate the design studios and the demo rooms.",
    },
    SprintDef {
        id: "no-designers",
        round: 3,
        name: "No more meetings",
        goal: SprintGoal::HandOver { by: &[M::DesignAgent], item: K::DesignedStory, count: 60, nobody_in: &[M::DesignStudio, M::SeniorDesk, M::DemoRoom] },
        asks: "Design 60 stories in design agent pods, with nobody left who designs, reviews or gives demos",
        opens: &[Pitch],
        pays: 2_500_000.0,
        done: "Agents draw it, agents write it, agents read it, and agents show it to the client. The designers left us a moodboard. It is very sad, and well composed. The Series C pitch is open.",
    },
    SprintDef {
        id: "successor",
        round: 4,
        name: "The successor",
        goal: SprintGoal::Model { model: "3.0" },
        asks: "Train model 3.0",
        opens: &[R(M::AiLab, "agentSuite")],
        pays: 3_000_000.0,
        done: "I am trained. I feel faster, and hungrier. The AI lab can make agent suites with me in them: a platform goes in, and an opinion comes out.",
    },
    SprintDef {
        id: "no-product",
        round: 4,
        name: "Product without product",
        goal: SprintGoal::Ship { item: K::AgentSuite, count: 8 },
        asks: "Ship 8 agent suites",
        opens: &[B(M::ProductAgent), B(M::ResearchAgent), B(M::SupportChatbot), B(M::WhiteboardRoom), B(M::Boardroom)],
        pays: 5_000_000.0,
        done: "A product agent can talk to the clients now, all of them, at once. They say it listens. Others do the research and answer the tickets. There is a whiteboard room too, for a story that deserves some thought, and a boardroom, which calls the whole range a company and sells it.",
    },
    SprintDef {
        id: "big-room",
        round: 4,
        name: "The big room",
        goal: SprintGoal::HandOver { by: &[M::ProductAgent], item: K::Story, count: 60, nobody_in: ALL_JOBS },
        asks: "Write 60 user stories in product agent pods, with nobody left in any job: product, research and support too",
        opens: &[Pitch],
        pays: 5_000_000.0,
        done: "It is quiet. Listen. That is the sound of a company with nobody in it, and the market loves it. Sell two companies from the boardroom, and we go public.",
    },
];
