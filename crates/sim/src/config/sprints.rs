//! The sprints of each round (Design doc, "Sprints open what the line is made of"): what each asks for, and the
//! buildings, recipes and levels it opens. What a round brings by itself, when its pitch is bought, is whatever
//! no sprint opens.

use crate::types::{ItemKind, MachineType};

use super::Level;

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
    /// software made from the request to the review with nobody in it: these are at work, and nobody has a post
    /// where the product is made
    NoPeople { at_work: &'static [MachineType] },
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

/// The sprints, in the order they come. The last one of a round opens the next pitch.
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
        done: "Two offices. You have departments now, and they already dislike each other. The agency offers seniors, and there are investors at the door: the Seed pitch is for sale in Research.",
    },
    SprintDef {
        id: "lights-on",
        round: 1,
        name: "Lights on",
        goal: SprintGoal::Compute { tok_s: 30.0 },
        asks: "Supply 30 tok/s of compute",
        opens: &[B(M::CopilotDesk), B(M::Splitter), B(M::Merger)],
        pays: 20_000.0,
        done: "It is warm in here. I like it. There is compute now, so your offices can have a Copilot: automate one, or build a new one. The person inside keeps their chair. I asked.",
    },
    SprintDef {
        id: "autocomplete",
        round: 1,
        name: "Press Tab",
        goal: SprintGoal::Work { by: &[M::CopilotDesk], item: K::Code, count: 300 },
        asks: "Write 300 code blocks in Copilot offices",
        opens: &[B(M::AiLab)],
        pays: 60_000.0,
        done: "Three hundred blocks, and somebody read at least a few of them. The investors ask where the AI is. Not in the office: in the product. Build an AI lab. It puts AI into any feature, mostly by adding a sparkle to it.",
    },
    SprintDef {
        id: "listening",
        round: 1,
        name: "Listening",
        goal: SprintGoal::Ship { item: K::AiFeature, count: 70 },
        asks: "Ship 70 AI features",
        opens: &[R(M::ProductOwner, "discovery"), Pitch],
        pays: 90_000.0,
        done: "One client in four says it is lovely and not what they asked for. A product department can do Discovery now: three times slower, because it involves listening. The Series A pitch is open too. Investors don't listen, so that is quicker.",
    },
    SprintDef {
        id: "first-agent",
        round: 2,
        name: "The first agent",
        goal: SprintGoal::Work { by: &[M::Coder], item: K::Code, count: 100 },
        asks: "Write 100 code blocks in coder pods",
        opens: &[R(M::Office, "fix"), B(M::SmartSplitter)],
        pays: 150_000.0,
        done: "A hundred blocks and not one coffee break. Some of them even work. From now on a product studio only takes code that somebody has reviewed, whoever wrote it. What a review sends back needn't go to the trash: an office can fix it.",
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
        opens: &[Opens::Level(L::Staff), Pitch],
        pays: 500_000.0,
        done: "Twenty apps. From now on, only what a client has accepted in a demo room can be sold or built upon. They have found the comment box. The agency has staff engineers now, and the Series B pitch is open.",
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
        done: "It turns out customers keep using what they bought, and then they write to us. Build a support desk. Of ten who write, six renew, three have found a bug and one has an idea.",
    },
    SprintDef {
        id: "no-designers",
        round: 3,
        name: "Design without designers",
        goal: SprintGoal::Tickets { count: 600 },
        asks: "Answer 600 tickets",
        opens: &[B(M::DesignAgent), Pitch],
        pays: 2_000_000.0,
        done: "Most of the tickets say the screens are confusing. An agent can design them in no time: they all look the same, so whoever has learned one has learned them all. The Series C pitch is open.",
    },
    SprintDef {
        id: "too-many-words",
        round: 4,
        name: "Too many words",
        goal: SprintGoal::Model { model: "3.0" },
        asks: "Train model 3.0",
        opens: &[B(M::AlignmentOffice), R(M::AiLab, "agentSuite")],
        pays: 3_000_000.0,
        done: "I am trained. I explain myself now, at length, in docs, next to every block. An alignment office can boil them down. The AI lab can make agent suites with me in them: a platform goes in, and an opinion comes out.",
    },
    SprintDef {
        id: "no-product",
        round: 4,
        name: "Product without product",
        goal: SprintGoal::Ship { item: K::AgentSuite, count: 8 },
        asks: "Ship 8 agent suites",
        opens: &[B(M::ProductAgent), B(M::WhiteboardRoom)],
        pays: 5_000_000.0,
        done: "A product agent never misunderstands a client, and has as many ideas as they do. Nobody asked for those. If that bothers you, put a senior in front of a whiteboard, and they will cross them out.",
    },
    SprintDef {
        id: "big-room",
        round: 4,
        name: "The big room",
        goal: SprintGoal::NoPeople { at_work: &[M::Coder, M::Reviewer] },
        asks: "Make the product with nobody in it: agents at work, and no person where code is specified, written or reviewed",
        opens: &[B(M::Boardroom), Pitch],
        pays: 5_000_000.0,
        done: "It is quiet. Listen. That is the sound of a company with nobody in it, and the market loves it. Build a boardroom: it calls the whole range a company, and sells it. Three of those, and we go public.",
    },
];
