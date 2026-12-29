//! What there is to do in each sprint of a round, in an order that works. It is what Aurora knows when somebody asks
//! her; nothing of it is shown unasked (Ivan, 2026-12-29).
//! `objectives.rs` in the crate root reads off the state how far each one is.

use crate::types::{ItemKind, MachineType};

/// What an objective waits for. Each has its check in the crate's `objectives.rs`; none is saved, so an
/// objective is done whenever the factory says so, however it got there.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ObjectiveGoal {
    /// an upgrade or an area bought in Research
    Own { upgrade: &'static str },
    /// this many of a building stand (a bigger version of it counts)
    Stand { building: MachineType, count: usize },
    /// one of these buildings is set to a recipe
    Run { building: MachineType, recipe: &'static str },
    /// this many of these buildings have somebody in them, set to a recipe if one is named
    Hire { building: MachineType, recipe: Option<&'static str>, count: usize },
    /// nobody works in one any more (research aside)
    Nobody { building: MachineType },
    /// one stands in this part of the campus
    StandIn { building: MachineType, area: &'static str },
    /// an item has arrived in one of these buildings
    Feed { item: ItemKind, to: MachineType },
    /// one of these buildings is on a network with something that supplies power
    Power { building: MachineType },
    /// the same for one set to a recipe
    PowerFor { building: MachineType, recipe: &'static str },
    /// the same for compute
    Compute { building: MachineType },
    /// this many of an item made since the game began
    Make { item: ItemKind, count: u64 },
    /// a training run finished
    Train { model: &'static str },
    /// a model has its score on the benchmark
    Score { model: &'static str },
    /// what the running sprint asks for: the last one of its list, added by itself
    Sprint,
    /// what the next pitch wants shipped this round
    Ship,
    /// the next pitch
    Pitch,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ObjectiveDef {
    /// rounds closed when it is asked for (0 = the Garage)
    pub round: usize,
    /// the sprint of the round it belongs to, from 0. One past the last: what is left before the pitch
    pub sprint: usize,
    /// the onboarding step (TUTORIAL) that opens the buildings it needs
    pub step: usize,
    pub goal: ObjectiveGoal,
    /// what to do, in a few words
    pub text: &'static str,
    /// how, and why. No key names: the interface adds the keys, which the player can change
    pub how: &'static str,
}

const fn first(step: usize, goal: ObjectiveGoal, text: &'static str, how: &'static str) -> ObjectiveDef {
    ObjectiveDef { round: 0, sprint: 0, step, goal, text, how }
}

const fn later(round: usize, sprint: usize, goal: ObjectiveGoal, text: &'static str, how: &'static str) -> ObjectiveDef {
    ObjectiveDef { round, sprint, step: 0, goal, text, how }
}

const fn stand(building: MachineType) -> ObjectiveGoal {
    ObjectiveGoal::Stand { building, count: 1 }
}

const fn hire(building: MachineType) -> ObjectiveGoal {
    ObjectiveGoal::Hire { building, recipe: None, count: 1 }
}

const fn more(building: MachineType, count: usize) -> ObjectiveGoal {
    ObjectiveGoal::Stand { building, count }
}

const fn feed(item: ItemKind, to: MachineType) -> ObjectiveGoal {
    ObjectiveGoal::Feed { item, to }
}

const fn own(upgrade: &'static str) -> ObjectiveGoal {
    ObjectiveGoal::Own { upgrade }
}

use ItemKind as K;
use MachineType as M;
use ObjectiveGoal::{Compute, Hire, Make, Nobody, Pitch, Power, PowerFor, Run, Score, Ship, StandIn, Train};

/// The objectives, sprint by sprint. Asking her for every one of them closes the first three pitches: a scripted novice does so in
/// `crates/client/tests/novice.rs`.
pub const OBJECTIVES: &[ObjectiveDef] = &[
    // The Garage. First client: the whole line, with a junior in every room.
    first(0, stand(M::Reception), "Build a reception", "Clients come in here and ask for things, forever. Leave room in front of its yellow output ports: the line gets long."),
    first(0, stand(M::ProductOwner), "Build a product department", "Somebody writes down there what the client seems to want. Put it a few steps in front of the reception."),
    first(0, feed(K::Request, M::ProductOwner), "Belt the requests into the product department", "Start the belt at an output port of the reception and end it at an input port of the department."),
    first(0, hire(M::ProductOwner), "Hire somebody for the product department", "In the panel of the building. You pay Hire & Sons once, and nobody ever asks about a salary."),
    first(1, stand(M::DesignStudio), "Build a design studio", "Nobody writes code for a story that has no screens. Put it after the product department."),
    first(1, feed(K::Story, M::DesignStudio), "Belt the user stories into the design studio", "From an output port of the product department to an input port of the studio."),
    first(1, hire(M::DesignStudio), "Hire somebody for the design studio", "A junior will do. Every room works as fast as whoever is in it."),
    first(2, stand(M::Office), "Build an office", "A designed story goes in, code blocks come out. Leave a little room on every side of it."),
    first(2, feed(K::DesignedStory, M::Office), "Belt the designed stories into the office", "From the design studio to the office's input port."),
    first(2, hire(M::Office), "Hire somebody for the office", "This one types."),
    first(2, Make { item: K::Code, count: 1 }, "Wait for the first code block", "The junior is typing. Give it a moment."),
    first(3, stand(M::ProductStudio), "Set up a build room", "It puts code blocks together into features. Put it on the output side of the office."),
    first(3, feed(K::Code, M::ProductStudio), "Belt code blocks into the build room", "From the output port of the office."),
    first(3, stand(M::ShipIt), "Build a shipping dock", "Everything the company sells leaves here, and the cash comes in."),
    first(3, feed(K::Feature, M::ShipIt), "Belt features into the shipping dock", "The first one ships as soon as the build room has code enough for it."),
    // Word of mouth: research.
    later(0, 1, stand(M::Lab), "Build an R&D lab", "People write papers there about how work gets done. Papers become research, and research makes the whole line better."),
    later(0, 1, hire(M::Lab), "Hire a researcher", "One is enough. There is room for two."),
    later(0, 1, Run { building: M::Office, recipe: "researchReview" }, "Set an office to research reviews", "Build another office, away from the first one, and choose Research review in its panel."),
    later(0, 1, Hire { building: M::Office, recipe: Some("researchReview"), count: 1 }, "Hire a reviewer for it", "They read the paper and ask for one more experiment."),
    later(0, 1, feed(K::Paper, M::Office), "Belt the papers into that office", "From the R&D lab."),
    later(0, 1, Run { building: M::Office, recipe: "research" }, "Set another office to research", "One more office, with Research chosen in its panel. It turns reviewed papers into research points."),
    later(0, 1, Hire { building: M::Office, recipe: Some("research"), count: 1 }, "Hire somebody for it", "In its panel, like the others."),
    later(0, 1, feed(K::ReviewedPaper, M::Office), "Belt the reviewed papers into it", "Nothing comes out of this office: the points go straight to the Research window."),
    // A real company: a second office.
    later(0, 2, own("story-template"), "Research the story template", "In the Research window, for research points. Every product department is faster from the moment you buy it."),
    later(0, 2, Hire { building: M::Office, recipe: Some("writeCode"), count: 2 }, "Put a second office to work on code", "The design studio has a second output port: belt it into a new office with somebody in it, and its code into the build room."),
    later(0, 3, Ship, "Ship features", "The investors want to see that somebody uses this. If it goes slowly, look for a machine with a red lamp."),
    later(0, 3, Pitch, "Pitch the Seed round", "Save up for it, then buy the pitch in Research. It closes the round and brings in the investors' money."),
    // Seed. Lights on: power and compute.
    later(1, 0, own("office-hall"), "Buy the office hall", "The Garage is full. The hall next door is twice as big, through the east gate."),
    later(1, 0, stand(M::CoalMine), "Build a coal mine in the hall", "AI runs on compute, compute on power, and power on coal."),
    later(1, 0, stand(M::Generator), "Build a generator", "It burns coal and powers everything its power lines reach."),
    later(1, 0, feed(K::Coal, M::Generator), "Belt coal into the generator", "From the coal mine. One mine feeds two generators."),
    later(1, 0, stand(M::Server), "Build a server", "It turns power into compute: the tokens that everything with AI in it thinks in."),
    later(1, 0, Power { building: M::Server }, "Power the server", "Run a power line from the power port of the generator to the power port of the server. Lines may cross belts."),
    // Sparkles: AI features.
    later(1, 1, stand(M::AiLab), "Build an AI lab", "It puts AI into a feature that worked fine without. The next pitch asks for exactly that."),
    later(1, 1, Power { building: M::AiLab }, "Power the AI lab", "Branch off the power line you have. Everything it touches is one network and shares what the generators supply."),
    later(1, 1, Compute { building: M::AiLab }, "Bring compute to the AI lab", "Branch off the compute line."),
    later(1, 1, feed(K::Feature, M::AiLab), "Send the features to the AI lab", "Take the belt away from the shipping dock and lead it through the gate, to the AI lab."),
    later(1, 1, feed(K::AiFeature, M::ShipIt), "Ship an AI feature", "Belt what the AI lab makes into a shipping dock. You can take the old one down: you get back what it cost."),
    // Press Tab: Copilot.
    later(1, 2, stand(M::CopilotDesk), "Put a Copilot in an office", "Automate an office in its panel: it stays where it is, and so does whoever works in it. Or build a new one."),
    later(1, 2, Power { building: M::CopilotDesk }, "Power the Copilot office", "Lead a power line from the hall to its power port. Lines go through the gate like belts do."),
    later(1, 2, Compute { building: M::CopilotDesk }, "Bring compute to the Copilot office", "A compute line from the server. Power and compute lines may share a cell."),
    later(1, 2, hire(M::CopilotDesk), "See that somebody is in it", "Copilot writes twice as much, and somebody has to say yes to it."),
    later(1, 2, Nobody { building: M::Office }, "Leave nobody who writes code by hand", "Automate every office that writes code. The ones that do research may stay as they are."),
    later(1, 3, Ship, "Ship AI features", "A better level in the slowest room makes the whole line faster. So does research."),
    later(1, 3, Pitch, "Pitch the Series A round", "Save up for it, then buy the pitch in Research."),
    // Series A. The first agent, and somebody to read what it writes.
    later(2, 0, stand(M::SeniorDesk), "Build a review room", "After this sprint nothing is made of code that nobody has read. Put this room in the code belt, before the build room."),
    later(2, 0, hire(M::SeniorDesk), "Hire a senior for the review room", "It takes a senior or better. They read everything, and sigh at some of it."),
    later(2, 0, feed(K::Code, M::SeniorDesk), "Belt the code into the review room", "All of it. It leaves by the output port, towards the build room."),
    later(2, 0, stand(M::Coder), "Put a coder agent to work", "Automate a Copilot office: it becomes a coder pod, and writes code out of the same stories. Whoever worked there is free for another post."),
    later(2, 0, Power { building: M::Coder }, "Power the coder pod", "It needs power like the office did."),
    later(2, 0, Compute { building: M::Coder }, "Bring compute to the coder pod", "An agent thinks a lot harder than a Copilot. If everything slows down, build another server."),
    // Something bigger: more of it.
    later(2, 1, more(M::Coder, 2), "Have two coder pods", "Automate another office, or build a pod: it eats data from a data mine as well as stories."),
    later(2, 1, more(M::Generator, 2), "Have two generators", "Agents are hungry. Belt the coal of another coal mine into the new one, and connect it to the power line."),
    later(2, 1, more(M::Server, 2), "Have two servers", "Each needs half of what a generator supplies. Connect it to the power line and to the compute line."),
    // Show and tell: apps.
    later(2, 2, stand(M::DemoRoom), "Build a demo room", "Clients want to see every feature before it goes on, and after this sprint they insist: nothing else is sold then. Put the room between the build room and the AI lab."),
    later(2, 2, feed(K::Feature, M::DemoRoom), "Belt the features into the demo room", "Straight from the build room."),
    later(2, 2, hire(M::DemoRoom), "Hire somebody for the demos", "Anybody will do. They click, the client nods."),
    later(2, 2, feed(K::AcceptedFeature, M::AiLab), "Belt the accepted features into the AI lab", "From the output port of the demo room."),
    later(2, 2, own("second-floor"), "Buy the second floor", "Apps need room. There is a whole floor over the hall for whatever you want to move."),
    later(2, 2, more(M::Generator, 3), "Have three generators", "The buildings for apps draw more power than you have. Belt the coal of another coal mine into the new ones, and connect them to the power line."),
    later(2, 2, more(M::Server, 3), "Have three servers", "The apps take compute too, and so does training. Connect them to the power line and to the compute line."),
    later(2, 2, stand(M::DataMine), "Build a data mine", "It scrapes the data that integrations are made of."),
    later(2, 2, Run { building: M::ProductStudio, recipe: "integration" }, "Set a build room to integrations", "Set up one more build room and choose Integration in its panel. It turns reviewed code and data into integrations."),
    later(2, 2, PowerFor { building: M::ProductStudio, recipe: "integration" }, "Power the build room for integrations", "And the data mine next to it."),
    later(2, 2, feed(K::Data, M::ProductStudio), "Belt data into the build room for integrations", "From the data mine."),
    later(2, 2, Make { item: K::Integration, count: 1 }, "Belt reviewed code into that build room", "Put a splitter behind the review room and lead one side here. If there is no room, take the build room down and set up a build room a little further on: you get back what it cost."),
    later(2, 2, Run { building: M::ProductStudio, recipe: "app" }, "Set a build room to apps", "One more build room, with App chosen in its panel. It wraps AI features and an integration into an app. An app sells for much more than what goes into it."),
    later(2, 2, PowerFor { building: M::ProductStudio, recipe: "app" }, "Power the build room for apps", "From any power line in the hall."),
    later(2, 2, feed(K::Integration, M::ProductStudio), "Belt integrations into the build room for apps", "Any of its input ports will do."),
    later(2, 2, feed(K::AiFeature, M::ProductStudio), "Belt AI features into the build room for apps", "Take the belt away from the shipping dock: they are worth more inside an app than on their own."),
    later(2, 2, feed(K::App, M::ShipIt), "Ship an app", "Belt the apps into a shipping dock. It takes everything the company sells."),
    // Nobody types: the first whole job.
    later(2, 3, Nobody { building: M::CopilotDesk }, "Leave nobody in a Copilot office", "Automate them in their panels: they become coder pods. Whoever worked there is free for another post, or for the world outside."),
    later(2, 3, Nobody { building: M::Office }, "Leave nobody in an office that writes code", "The same. Offices that do research may stay."),
    later(2, 3, feed(K::AcceptedFeature, M::AiLab), "Send only accepted features to the AI lab", "Clients insist now. Put a demo room between the build room and the AI lab, if there is none, and clear the jam in the lab's panel."),
    later(2, 4, Train { model: "2.0" }, "Train model 2.0", "The next pitch needs it. The run takes a share of the servers' compute until it is done."),
    later(2, 4, Ship, "Ship apps", "Find the slowest machine and give it more of whatever it waits for. Research sells speed as well."),
    later(2, 4, Pitch, "Pitch the Series B round", "Save up for it, then buy the pitch in Research."),
    // Series B. Nobody looks: agents review.
    later(3, 0, stand(M::Reviewer), "Put a reviewer agent to work", "Automate the review room, or build a pod. It reads faster than any senior, and never sighs."),
    later(3, 0, Power { building: M::Reviewer }, "Power the reviewer pod", "From any power line on its floor."),
    later(3, 0, Compute { building: M::Reviewer }, "Bring compute to the reviewer pod", "From any compute line on its floor."),
    later(3, 0, feed(K::Code, M::Reviewer), "Belt code into the reviewer pod", "What it has read goes on to the build room."),
    // After delivery: platforms.
    later(3, 1, own("annex"), "Buy the annex", "Across the glass bridge from the second floor. The platforms need the room."),
    later(3, 1, stand(M::EvalBench), "Build an eval bench", "Put it in the belt of reviewed code. It writes the reports that platforms are sold with."),
    later(3, 1, Power { building: M::EvalBench }, "Power the eval bench", "From any power line on its floor."),
    later(3, 1, Compute { building: M::EvalBench }, "Bring compute to the eval bench", "From any compute line on its floor. If everything slows down now, build another server."),
    later(3, 1, feed(K::Code, M::EvalBench), "Belt reviewed code into the eval bench", "The code goes on by the pass port. The eval reports have a port of their own."),
    later(3, 1, Run { building: M::ProductStudio, recipe: "platform" }, "Set a build room to platforms", "In its panel. It puts apps behind one login, adds an eval report, and calls it a platform. There is room for it in the annex."),
    later(3, 1, PowerFor { building: M::ProductStudio, recipe: "platform" }, "Power the build room for platforms", "In the annex that takes a power trunk line, which starts at the east wall of the second floor."),
    later(3, 1, feed(K::EvalReport, M::ProductStudio), "Send it the eval reports", "To the annex they go over a belt bridge. They are few, so one bridge has plenty of room."),
    later(3, 1, feed(K::App, M::ProductStudio), "Send it the apps", "Take them away from the shipping dock."),
    later(3, 1, feed(K::Platform, M::ShipIt), "Ship a platform", "Put a shipping dock next to the build room for platforms."),
    // The queue: support.
    later(3, 2, stand(M::SupportDesk), "Build a support desk", "Everything you have delivered comes back as tickets, by itself. No belt brings them."),
    later(3, 2, hire(M::SupportDesk), "Hire somebody for the support desk", "Two fit in. Every customer who renews pays again."),
    later(3, 2, feed(K::Request, M::ProductOwner), "Belt their requests into a product department", "From the output port of the support desk: customers have ideas, too."),
    // No more meetings: agents draw and give the demos, and nobody reads.
    later(3, 3, stand(M::DesignAgent), "Put a design agent to work", "Automate the design studio, or build a pod. It draws a screen in a second."),
    later(3, 3, Power { building: M::DesignAgent }, "Power the design agent pod", "From any power line on its floor."),
    later(3, 3, Compute { building: M::DesignAgent }, "Bring compute to the design agent pod", "From any compute line on its floor."),
    later(3, 3, feed(K::Story, M::DesignAgent), "Belt user stories into it", "From the product department, as before."),
    later(3, 3, Nobody { building: M::DesignStudio }, "Leave nobody in a design studio", "Automate every one of them, or take them down."),
    later(3, 3, Nobody { building: M::SeniorDesk }, "Leave nobody in a review room", "Reviewer pods read everything from here on."),
    later(3, 3, stand(M::DemoAgent), "Put a demo agent to work", "Automate a demo room, or build a pod. The client nods as before."),
    later(3, 3, Power { building: M::DemoAgent }, "Power the demo agent pod", "From any power line on its floor."),
    later(3, 3, Compute { building: M::DemoAgent }, "Bring compute to the demo agent pod", "From any compute line on its floor."),
    later(3, 3, Nobody { building: M::DemoRoom }, "Leave nobody in a demo room", "Automate every one of them, or take them down."),
    later(3, 4, Ship, "Ship platforms", "A platform eats apps, so it is the app line that sets the pace. More compute makes most of it faster."),
    later(3, 4, Pitch, "Pitch the Series C round", "Save up for it, then buy the pitch in Research."),
    // Series C. The successor: model 3.0.
    later(4, 0, own("data-center"), "Buy the data center", "South of the yard. A server in it gives twice the compute for the same power."),
    later(4, 1, StandIn { building: M::Server, area: "data-center" }, "Put servers in the data center", "Bring them power through a trunk line, which starts at the south wall of the hall."),
    later(4, 1, stand(M::ComputeTrunk), "Bring their compute back", "A compute trunk line, from the data center to the hall."),
    // Product without product: agent suites.
    later(4, 1, Run { building: M::AiLab, recipe: "agentSuite" }, "Set an AI lab to agent suites", "One more AI lab, with Agent suite chosen in its panel. It trains model 3.0 on what a platform's customers type, and an agent suite comes out."),
    later(4, 1, feed(K::Platform, M::AiLab), "Belt platforms into that AI lab", "Instead of shipping them. It needs power, and a lot of compute."),
    later(4, 1, feed(K::AgentSuite, M::ShipIt), "Ship an agent suite", "Belt them into a shipping dock."),
    // The big room: nobody left.
    later(4, 2, stand(M::ProductAgent), "Put a product agent to work", "Automate a product department, or build a pod behind a reception. It talks to all the clients at once."),
    later(4, 2, Power { building: M::ProductAgent }, "Power the product agent pod", "From any power line on its floor."),
    later(4, 2, Compute { building: M::ProductAgent }, "Bring compute to the product agent pod", "From any compute line on its floor."),
    later(4, 2, feed(K::Request, M::ProductAgent), "Belt requests into it", "From a reception, as before. Its stories go on to a design agent pod."),
    later(4, 2, Nobody { building: M::ProductOwner }, "Leave nobody in a product department", "Automate every one of them, or take them down."),
    later(4, 2, Nobody { building: M::DesignStudio }, "Leave nobody in a design studio", "Design agent pods can do all of it."),
    later(4, 2, Nobody { building: M::Office }, "Leave nobody in an office that writes code", "Coder pods can do all of it."),
    later(4, 2, Nobody { building: M::SeniorDesk }, "Leave nobody in a review room", "Reviewer pods can do all of it."),
    later(4, 2, Nobody { building: M::DemoRoom }, "Leave nobody in a demo room", "Demo agent pods can do all of it."),
    later(4, 2, stand(M::ResearchAgent), "Put a research agent to work", "Automate an R&D lab, or build a pod. It earns points by itself: the offices that did research are free to go."),
    later(4, 2, Power { building: M::ResearchAgent }, "Power the research agent pod", "From any power line on its floor."),
    later(4, 2, Compute { building: M::ResearchAgent }, "Bring compute to the research agent pod", "From any compute line on its floor."),
    later(4, 2, Nobody { building: M::Lab }, "Leave nobody who does research", "In the R&D labs, and in the offices that handled their papers."),
    later(4, 2, stand(M::SupportChatbot), "Let a chatbot answer the customers", "Automate a support desk, or build one. The customers will notice in a year or two."),
    later(4, 2, Nobody { building: M::SupportDesk }, "Leave nobody in a support desk", "Automate every one of them, or take them down."),
    later(4, 3, stand(M::Boardroom), "Build a boardroom", "It puts the whole range on the table, calls it a company and sells it on the spot. No shipping dock needed."),
    later(4, 3, feed(K::AgentSuite, M::Boardroom), "Belt agent suites into the boardroom", "Straight from the AI lab that makes them."),
    later(4, 3, feed(K::App, M::Boardroom), "Belt apps into the boardroom", "Split them: some for the platforms, some for the board."),
    later(4, 3, feed(K::AcceptedFeature, M::Boardroom), "Belt accepted features into the boardroom", "Without AI in them, for once. Put a splitter behind the demo room."),
    later(4, 3, Ship, "Sell companies", "Each takes everything the factory makes. This is the time to rebuild it around model 3.0."),
    later(4, 3, Pitch, "Go public", "Save up for it, then buy the pitch in Research. You will be thanked for your service."),
    // After the IPO: bigger buildings, and the benchmark. `after_ipo` goes on from there.
    later(5, 0, own("campus-yard"), "Buy the campus yard", "Room for buildings that come by the hall, through the south gates of the office hall."),
    later(5, 0, stand(M::TurbineHall), "Build a turbine hall", "Eight generators under one roof. It wants the coal of two mines."),
    later(5, 0, stand(M::GpuHall), "Build a GPU hall", "Ten servers in one building. Plain compute lines carry less than it gives: use better ones."),
    later(5, 0, Power { building: M::GpuHall }, "Power the GPU hall", "Straight from the turbine hall: it takes half of what that supplies."),
    later(5, 0, stand(M::Swarm), "Build a coder hive", "Four coder agents in one building, on data, power and compute like any other."),
    later(5, 0, Train { model: "4.0" }, "Train model 4.0", "The smartest model ever, until the next one."),
    later(5, 0, Score { model: "4.0" }, "Put model 4.0 on the benchmark", "Run it in a coder pod or a hive that has everything it needs, at full speed for a minute."),
];
