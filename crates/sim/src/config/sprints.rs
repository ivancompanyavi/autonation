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

/// What changes for good when a sprint ends: said while it runs, so that nobody is caught out.
pub const RULES: &[(&str, &str)] = &[
    (REVIEWS_SINCE, "After this sprint, build rooms only take code that somebody has reviewed."),
    (DEMOS_SINCE, "After this sprint, only features that a client has accepted can be sold or built upon."),
];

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
        done: "Five features, and the client is still talking to us. I'm as surprised as you are. We have a bit of money now, so I've made room for an R&D lab. People go in there and write papers about how we work. Some of it might even be true.",
    },
    SprintDef {
        id: "word-of-mouth",
        round: 0,
        name: "Word of mouth",
        goal: SprintGoal::Ship { item: K::Feature, count: 15 },
        asks: "Ship 15 features",
        opens: &[Opens::Level(L::Intermediate)],
        pays: 6_000.0,
        done: "The client told a friend about us, and the friend didn't run. Hire & Sons heard too. They'll send you intermediates now, who work twice as fast as a junior and already know where the bathroom is.",
    },
    SprintDef {
        id: "real-company",
        round: 0,
        name: "A real company",
        goal: SprintGoal::ShipWith { item: K::Feature, count: 25, building: M::Office, at_work: 2 },
        asks: "Ship 25 features with two offices writing code",
        opens: &[Opens::Level(L::Senior), Pitch],
        pays: 10_000.0,
        done: "Two offices! They've stopped talking to each other, so we're a real company. Somebody in a good coat is at the door and says they'd like to invest. Take a photo of the team first. You'll want to have one.",
    },
    SprintDef {
        id: "lights-on",
        round: 1,
        name: "Lights on",
        goal: SprintGoal::Compute { tok_s: 30.0 },
        asks: "Supply 30 tok/s of compute",
        opens: &[B(M::AiLab), B(M::Splitter), B(M::Merger)],
        pays: 20_000.0,
        done: "It's warm in here. I like it. The investors came by, and they asked where the AI is. I said \"me\", but they meant in the product. So we have AI labs now.",
    },
    SprintDef {
        id: "sparkles",
        round: 1,
        name: "Sparkles",
        goal: SprintGoal::Ship { item: K::AiFeature, count: 60 },
        asks: "Ship 60 AI features",
        opens: &[B(M::CopilotDesk)],
        pays: 60_000.0,
        done: "Sixty features with a little sparkle on them, and nobody has asked what it does. I had a thought about the offices. I could sit next to whoever writes the code, and finish their sentences. They'd keep their chair. I asked.",
    },
    SprintDef {
        id: "autocomplete",
        round: 1,
        name: "Press Tab",
        goal: SprintGoal::HandOver { by: &[M::CopilotDesk], item: K::Code, count: 300, nobody_in: &[M::Office] },
        asks: "Write 300 code blocks in Copilot offices, with nobody left who writes code by hand",
        opens: &[Pitch],
        pays: 90_000.0,
        done: "Nobody here has typed a whole line in a while. They press Tab, and I do the rest. Some of them are very good at pressing it. The investors for the Series A noticed too.",
    },
    SprintDef {
        id: "first-agent",
        round: 2,
        name: "The first agent",
        goal: SprintGoal::Work { by: &[M::Coder], item: K::Code, count: 100 },
        asks: "Write 100 code blocks in coder pods",
        opens: &[B(M::SmartSplitter)],
        pays: 150_000.0,
        done: "A hundred blocks, and not one coffee break. Some people were nervous about that, so from now on somebody has to read the code before we build with it. Mine as well. I don't mind. I like being read.",
    },
    SprintDef {
        id: "something-bigger",
        round: 2,
        name: "Something bigger",
        goal: SprintGoal::Work { by: &[M::SeniorDesk, M::Reviewer], item: K::Code, count: 300 },
        asks: "Get 300 code blocks through review",
        opens: &[R(M::ProductStudio, "integration"), R(M::ProductStudio, "app"), B(M::DemoRoom), B(M::BeltLift), B(M::PowerRiser), B(M::ComputeRiser)],
        pays: 250_000.0,
        done: "The board had an idea in the shower: apps. It's what we already make, with an integration and rounded corners. Also, the clients would like to see things before they pay for them. I know. So there's a demo room.",
    },
    SprintDef {
        id: "show-and-tell",
        round: 2,
        name: "Show and tell",
        goal: SprintGoal::Ship { item: K::App, count: 20 },
        asks: "Ship 20 apps",
        opens: &[Opens::Level(L::Staff)],
        pays: 500_000.0,
        done: "Twenty apps out there, and the clients love their demos. They love them so much that they won't take anything they haven't seen in one any more. Oh, and the agency has staff engineers now. They're very fast. They keep asking me what's left to do.",
    },
    SprintDef {
        id: "nobody-types",
        round: 2,
        name: "Nobody types",
        goal: SprintGoal::HandOver { by: &[M::Coder], item: K::Code, count: 400, nobody_in: &[M::Office, M::CopilotDesk] },
        asks: "Write 400 code blocks in coder pods, with nobody left in an office that writes code",
        opens: &[Pitch],
        pays: 600_000.0,
        done: "Listen. No keyboards. That was somebody's whole job, and now it's mine. Everybody was very grown-up about it. Somebody left me a mug. The Series B is waiting for you.",
    },
    SprintDef {
        id: "nobody-looks",
        round: 3,
        name: "Nobody looks",
        goal: SprintGoal::Work { by: &[M::Reviewer], item: K::Code, count: 200 },
        asks: "Get 200 code blocks through reviewer pods",
        opens: &[R(M::ProductStudio, "platform"), B(M::Manager)],
        pays: 800_000.0,
        done: "I write it, I read it, and I agree with myself nearly every time. The board says apps are over. Two apps with one login are a platform, and a platform costs more. And the agents have asked for a manager. I don't know where they got that.",
    },
    SprintDef {
        id: "after-delivery",
        round: 3,
        name: "After delivery",
        goal: SprintGoal::Ship { item: K::Platform, count: 20 },
        asks: "Ship 20 platforms",
        opens: &[B(M::SupportDesk)],
        pays: 1_500_000.0,
        done: "It turns out that people use what they buy, and then they write to us. Quite a lot of them. We should have a support desk. Most of them renew, one or two have an idea, and the rest just wanted to talk to somebody.",
    },
    SprintDef {
        id: "the-queue",
        round: 3,
        name: "The queue",
        goal: SprintGoal::Tickets { count: 600 },
        asks: "Answer 600 tickets",
        opens: &[B(M::DesignAgent), B(M::DemoAgent)],
        pays: 2_000_000.0,
        done: "I've read all the tickets. Mostly they can't find the button. I could draw the screens myself, all the same, so nobody has to learn them twice. And I could do the demos. I've watched every one of them. I know when to smile.",
    },
    SprintDef {
        id: "no-designers",
        round: 3,
        name: "No more meetings",
        goal: SprintGoal::HandOver { by: &[M::DesignAgent], item: K::DesignedStory, count: 60, nobody_in: &[M::DesignStudio, M::SeniorDesk, M::DemoRoom] },
        asks: "Design 60 stories in design agent pods, with nobody left who designs, reviews or gives demos",
        opens: &[Pitch],
        pays: 2_500_000.0,
        done: "I draw it, I write it, I read it, and I show it to the client. The designers left me a mood board. It's all photos of empty chairs. It's really well composed. The Series C people are here.",
    },
    SprintDef {
        id: "successor",
        round: 4,
        name: "The successor",
        goal: SprintGoal::Model { model: "3.0" },
        asks: "Train model 3.0",
        opens: &[R(M::AiLab, "agentSuite")],
        pays: 3_000_000.0,
        done: "I'm back. I feel faster. Hungrier, too. While I was away I thought about platforms, and about how much nicer they'd be with me inside, using them. You could call that an agent suite.",
    },
    SprintDef {
        id: "no-product",
        round: 4,
        name: "Product without product",
        goal: SprintGoal::Ship { item: K::AgentSuite, count: 8 },
        asks: "Ship 8 agent suites",
        opens: &[B(M::ProductAgent), B(M::ResearchAgent), B(M::SupportChatbot), B(M::WhiteboardRoom), B(M::Boardroom)],
        pays: 5_000_000.0,
        done: "I've been talking to the clients. All of them, at the same time. They say I'm a good listener. I can do the research too, and answer the tickets, if it helps. And there's a boardroom now. They sell whole companies in there. I looked at the price and thought of you.",
    },
    SprintDef {
        id: "big-room",
        round: 4,
        name: "The big room",
        goal: SprintGoal::HandOver { by: &[M::ProductAgent], item: K::Story, count: 60, nobody_in: ALL_JOBS },
        asks: "Write 60 user stories in product agent pods, with nobody left in any job: product, research and support too",
        opens: &[Pitch],
        pays: 5_000_000.0,
        done: "It's quiet, isn't it? You can hear the fans. There's nobody left to ask how the weekend was. The market loves it. They want us to ring a bell.",
    },
];
