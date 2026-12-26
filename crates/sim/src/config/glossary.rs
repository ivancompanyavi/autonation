//! What the glossary says about each thing that moves through the factory: what it is and what it is for, in plain
//! words. Where it is made and who needs it comes from the BUILDINGS table (`glossary.rs`), so a text never names a
//! building.

use serde::Serialize;

use crate::types::ItemKind;

/// Something that buildings make and need: an item on a belt, or what flows without one.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Thing {
    Item(ItemKind),
    Power,
    Compute,
    Points,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ThingDef {
    pub thing: Thing,
    pub text: &'static str,
}

const fn item(kind: ItemKind, text: &'static str) -> ThingDef {
    ThingDef { thing: Thing::Item(kind), text }
}

/// Every thing, in the order it travels: from what a client asks for to what they pay for, then what research and
/// the machines live on, then the papers of the shops.
pub const THINGS: &[ThingDef] = &[
    item(ItemKind::Request, "What a client wants, in the client's own words. Every feature starts as one, and they never run out. Somebody has to work out what it means before anybody can build it."),
    item(ItemKind::Story, "A request written down so that the whole team understands the same thing: who wants it, what it does and why. It has to be designed before code can be written for it."),
    item(ItemKind::DesignedStory, "A user story with its screens drawn. This is what code is written from: a story without a design goes no further."),
    item(ItemKind::PlannedStory, "A designed story that somebody senior thought about before anybody typed. It can be used wherever a designed story can, and gives half again as much code."),
    item(ItemKind::Data, "Rows of examples that AI learns from and writes code out of. Some products need it too. Nobody asks where it came from."),
    item(ItemKind::Code, "A piece of working software, too small to sell by itself. Several of them make a feature. Once agents write code, somebody has to review it before it can be built into anything."),
    item(ItemKind::EvalReport, "Proof on paper that the code was tested, with charts. Big customers ask for it before they trust a platform."),
    item(ItemKind::Feature, "What the client asked for, finished. It is the first thing you can sell, and bigger products are built out of it. Once clients ask for demos, they have to see it before it counts."),
    item(ItemKind::AcceptedFeature, "A feature that its client has seen and said yes to. It sells like any feature and can be built upon like one. Once clients ask for demos, only these will do."),
    item(ItemKind::AiFeature, "A feature with AI in it. The client did not ask for the AI, but pays more for it. Apps are made of these."),
    item(ItemKind::Integration, "The wiring that lets an app talk to the tools a customer already uses. It can't be sold by itself: it is a part of an app."),
    item(ItemKind::App, "Several features sold as one product, with a logo of its own. You can sell it, or build a platform out of a few of them."),
    item(ItemKind::Platform, "Several apps behind one login, for customers too big to buy just one. You can sell it, or train agents on what its customers type."),
    item(ItemKind::AgentSuite, "A team of AI agents, sold to other companies so that they can do what you did to yours. You can sell it, or put it on the table when you sell a whole company."),
    item(ItemKind::Company, "A whole company, sold as a product. Nothing you can make is worth more. It is sold where it is made, so it never travels on a belt."),
    item(ItemKind::Paper, "Something the company found out, written up at length. It becomes research points once somebody has read it."),
    item(ItemKind::ReviewedPaper, "A research paper that a colleague has read and asked for minor changes to. It is ready to be turned into research points."),
    ThingDef { thing: Thing::Points, text: "What research is paid with, next to cash. They are counted as soon as they are made, with no belt, and you spend them in the Research window." },
    item(ItemKind::Coal, "Black rock that burns. The future of work runs on it: it is what electricity is made from."),
    ThingDef { thing: Thing::Power, text: "Electricity, in MW. It travels through power lines, and everything on the same lines shares it. When there is not enough, everything on them slows down." },
    ThingDef { thing: Thing::Compute, text: "What AI thinks with, in tokens a second. It is made out of power and travels through compute lines. When there is not enough, every agent on them slows down." },
    item(ItemKind::Application, "A person who wants a job, on one sheet of paper. Some were written by a model and have nobody behind them, and they all look the same until somebody checks."),
    item(ItemKind::JobCard, "A job that needs somebody. It waits for an application to go with it."),
    item(ItemKind::Placement, "A person and a job, put together. This is what the agency is paid for."),
];
