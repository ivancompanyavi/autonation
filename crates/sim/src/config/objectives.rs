//! What there is to do in each round, in an order that works: the objectives list of the interface.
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
    /// what the next pitch wants shipped this round
    Ship,
    /// the next pitch
    Pitch,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ObjectiveDef {
    /// rounds closed when it is asked for (0 = the Garage)
    pub round: usize,
    /// the onboarding step (TUTORIAL) that opens the buildings it needs
    pub step: usize,
    pub goal: ObjectiveGoal,
    /// what to do, in a few words
    pub text: &'static str,
    /// how, and why. No key names: the interface adds the keys, which the player can change
    pub how: &'static str,
}

const fn garage(step: usize, goal: ObjectiveGoal, text: &'static str, how: &'static str) -> ObjectiveDef {
    ObjectiveDef { round: 0, step, goal, text, how }
}

const fn later(round: usize, goal: ObjectiveGoal, text: &'static str, how: &'static str) -> ObjectiveDef {
    ObjectiveDef { round, step: 0, goal, text, how }
}

const fn stand(building: MachineType) -> ObjectiveGoal {
    ObjectiveGoal::Stand { building, count: 1 }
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
use ObjectiveGoal::{Compute, Make, Pitch, Power, PowerFor, Run, Score, Ship, StandIn, Train};

/// The objectives, round by round. Following only these closes the first three pitches: a scripted novice does so in
/// `crates/client/tests/novice.rs`.
pub const OBJECTIVES: &[ObjectiveDef] = &[
    // The Garage: people only.
    garage(0, stand(M::University), "Build a university", "It turns out junior developers, forever, for free. Leave room in front of its yellow output ports."),
    garage(0, stand(M::ProductOwner), "Build a product department", "Product owners write user stories there: what the developers are supposed to build."),
    garage(0, stand(M::Office), "Build an office", "A developer and a user story go in, code comes out. Put it a few steps from the other two."),
    garage(0, feed(K::Junior, M::Office), "Belt juniors into the office", "Start the belt at an output port of the university and end it at an input port of the office."),
    garage(0, feed(K::Story, M::Office), "Belt user stories into the office", "From the product department to the office's other input port. One belt per port."),
    garage(0, Make { item: K::Code, count: 1 }, "Wait for the first code block", "The junior is typing. Give it a moment."),
    garage(1, stand(M::ProductStudio), "Build a product studio", "It puts code blocks together into features. Put it on the output side of the office."),
    garage(1, stand(M::ShipIt), "Build a shipping dock", "Everything the company sells leaves here, and the cash comes in."),
    garage(1, feed(K::Code, M::ProductStudio), "Belt code blocks into the product studio", "From the output port of the office. Bugs come out of another port: leave that one for later."),
    garage(1, feed(K::Feature, M::ShipIt), "Belt features into the shipping dock", "The first one ships as soon as the studio has code enough for it."),
    garage(2, own("mentoring"), "Buy the Mentoring program", "Juniors write bugs, and an office full of bugs stops. This opens the bug bash room, which puts them to use."),
    garage(2, stand(M::BugBash), "Build a bug bash room", "A junior fixes bugs there and comes out an intermediate, who writes more code with fewer bugs."),
    garage(2, feed(K::Bug, M::BugBash), "Belt bugs into the bug bash room", "From the bug port of the office. While bugs have somewhere to go, the office keeps working."),
    garage(2, feed(K::Junior, M::BugBash), "Belt juniors into the bug bash room", "The university has a second output port."),
    garage(2, feed(K::Intermediate, M::Office), "Send intermediates to the office", "Join their belt to the one that brings the juniors: an office takes any developer."),
    garage(3, own("stand-ups"), "Buy Stand-ups", "A faster office pays for itself long before the pitch. The other upgrades of the round are worth a look too."),
    garage(3, Ship, "Ship features", "The investors want to see that somebody uses this. If it goes slowly, look for a machine with a red lamp."),
    garage(3, Pitch, "Pitch the Seed round", "Save up for it, then buy the pitch in Research. It closes the round and brings in the investors' money."),
    // Seed: the first machines that need power, for the first product with AI in it.
    later(1, own("office-hall"), "Buy the office hall", "The Garage is full. The hall next door is twice as big, through the east gate."),
    later(1, stand(M::CoalMine), "Build a coal mine in the hall", "AI runs on compute, compute on power, and power on coal."),
    later(1, stand(M::Generator), "Build a generator", "It burns coal and powers everything its power lines reach."),
    later(1, feed(K::Coal, M::Generator), "Belt coal into the generator", "From the coal mine. One mine feeds two generators."),
    later(1, stand(M::Server), "Build a server", "It turns power into compute: the tokens that everything with AI in it thinks in."),
    later(1, Power { building: M::Server }, "Power the server", "Run a power line from the power port of the generator to the power port of the server. Lines may cross belts."),
    later(1, stand(M::AiLab), "Build an AI lab", "It puts AI into a feature that worked fine without. The next pitch asks for exactly that."),
    later(1, Power { building: M::AiLab }, "Power the AI lab", "Branch off the power line you have. Everything it touches is one network and shares what the generators supply."),
    later(1, Compute { building: M::AiLab }, "Bring compute to the AI lab", "A compute line from the server to the AI lab. Power and compute lines may share a cell."),
    later(1, feed(K::Feature, M::AiLab), "Send the features to the AI lab", "Take the belt away from the shipping dock and lead it through the gate, to the AI lab."),
    later(1, feed(K::AiFeature, M::ShipIt), "Ship an AI feature", "Belt what the AI lab makes into a shipping dock. You can take the old one down: you get back what it cost."),
    later(1, own("senior-track"), "Buy the Senior track", "It opens the hackathon hall, which makes seniors. After the next round every code block needs one to review it."),
    later(1, own("copilot-licences"), "Buy the Copilot licences", "They open the Copilot office: half the people for the same code. The people have been told it is a tool."),
    later(1, Ship, "Ship AI features", "Upgrades for the university, the product department and the office make the whole line faster."),
    later(1, Pitch, "Pitch the Series A round", "Save up for it, then buy the pitch in Research. From then on product studios only take reviewed code, so the old line will stop."),
    // Series A: review, apps, and the first model of our own.
    later(2, own("second-floor"), "Buy the second floor", "From now on code needs reviewing, so it needs a new line. There is a whole floor over the hall for it."),
    later(2, stand(M::CopilotDesk), "Build a Copilot office", "Upstairs, with a university and a product department of its own, like the office in the Garage. Or automate an office that you have."),
    later(2, stand(M::PowerRiser), "Bring power upstairs", "Place a power riser: its other end appears on the floor below. Run power lines to both ends."),
    later(2, Power { building: M::CopilotDesk }, "Power the Copilot office", "From the generator to the riser downstairs, and from the riser to the office upstairs."),
    later(2, stand(M::ComputeRiser), "Bring compute upstairs", "A compute riser does for compute lines what the other one does for power."),
    later(2, Compute { building: M::CopilotDesk }, "Bring compute to the Copilot office", "From the server to the riser downstairs, and from the riser to the office upstairs."),
    later(2, stand(M::SeniorDesk), "Build a review room", "Every code block goes past it. Good ones leave by the output port, bad ones by the reject port: put a trash there."),
    later(2, feed(K::Code, M::SeniorDesk), "Belt code into the review room", "Nobody is there to read it yet: put a splitter in the belt and lead some of it to a trash. Seniors are made with the help of bugs, and an office that is full of code makes none."),
    later(2, stand(M::Hackathon), "Build a hackathon hall", "An intermediate and two coffees go in, a senior comes out. It needs a bug bash room for the intermediates and a coffee machine."),
    later(2, Make { item: K::Senior, count: 1 }, "Make a senior", "Bugs and juniors into the bug bash room, its intermediates into the hackathon hall, and coffee into the hall's other port."),
    later(2, feed(K::Senior, M::SeniorDesk), "Belt seniors into the review room", "Each one reads a few blocks and has then seen enough, so they have to keep coming. Let a splitter send the ones too many to a trash."),
    later(2, stand(M::BeltLift), "Send the reviewed code downstairs", "Place a belt lift where the belt ends upstairs. It lets the code out on the floor below."),
    later(2, more(M::Generator, 3), "Build two more generators", "The buildings for apps draw more power than you have. Belt the coal of another coal mine into both."),
    later(2, more(M::Server, 2), "Build another server", "The apps take compute too. Connect it to the new generators."),
    later(2, more(M::ProductStudio, 2), "Build another product studio", "The one in the Garage still gets code that nobody reviewed, so it stays shut. Put a splitter behind the lift and lead one side to this one."),
    later(2, more(M::AiLab, 2), "Build another AI lab", "Belt the features of the new studio into it. It needs power and compute, like the first."),
    later(2, stand(M::DataMine), "Build a data mine", "It scrapes the data that integrations are made of."),
    later(2, Run { building: M::ProductStudio, recipe: "integration" }, "Set a studio to integrations", "Build one more product studio and choose Integration in its panel. It turns reviewed code and data into integrations."),
    later(2, PowerFor { building: M::ProductStudio, recipe: "integration" }, "Power the integration studio", "And the data mine next to it."),
    later(2, feed(K::Data, M::ProductStudio), "Belt data into the integration studio", "From the data mine."),
    later(2, Make { item: K::Integration, count: 1 }, "Belt reviewed code into the integration studio", "From another side of the splitter behind the lift."),
    later(2, Run { building: M::ProductStudio, recipe: "app" }, "Set a studio to apps", "One more product studio, with App chosen in its panel. It wraps AI features and an integration into an app. An app sells for much more than what goes into it."),
    later(2, PowerFor { building: M::ProductStudio, recipe: "app" }, "Power the app studio", "From any power line in the hall."),
    later(2, feed(K::Integration, M::ProductStudio), "Belt integrations into the app studio", "Any of its input ports will do."),
    later(2, feed(K::AiFeature, M::ProductStudio), "Belt AI features into the app studio", "All of them: they are worth more inside an app than on their own."),
    later(2, feed(K::App, M::ShipIt), "Ship an app", "Belt the apps into a shipping dock. It takes everything the company sells."),
    later(2, Train { model: "2.0" }, "Train model 2.0", "The next pitch needs it. The run takes a share of the servers' compute until it is done."),
    later(2, Ship, "Ship apps", "Find the slowest machine and give it more of whatever it waits for. Research sells speed as well."),
    later(2, Pitch, "Pitch the Series B round", "Save up for it, then buy the pitch in Research."),
    // Series B: tests, and platforms made of apps.
    later(3, own("annex"), "Buy the annex", "Across the glass bridge from the second floor. The platforms need the room."),
    later(3, stand(M::EvalBench), "Build an eval bench", "Put it in the belt of reviewed code, before the lift. It finds the bad blocks that a reviewer lets through."),
    later(3, Power { building: M::EvalBench }, "Power the eval bench", "From any power line on its floor."),
    later(3, Compute { building: M::EvalBench }, "Bring compute to the eval bench", "From any compute line on its floor. If everything slows down now, build another server."),
    later(3, feed(K::Code, M::EvalBench), "Belt reviewed code into the eval bench", "Good blocks go on by the pass port, bad ones by the reject port, towards a trash. Its eval reports have a port of their own."),
    later(3, StandIn { building: M::ProductStudio, area: "annex" }, "Build a product studio in the annex", "Choose Platform in its panel. It puts apps behind one login, adds an eval report, and calls it a platform."),
    later(3, more(M::BeltBridge, 2), "Build two belt bridges", "They start at the east wall of the second floor and cross to the annex: one for the apps, one for the eval reports."),
    later(3, stand(M::PowerTrunk), "Run a power trunk line to the annex", "It starts at the same wall. Connect a power line to both of its ends."),
    later(3, Run { building: M::ProductStudio, recipe: "platform" }, "Set it to platforms", "In its panel. The apps go in together with the reports."),
    later(3, PowerFor { building: M::ProductStudio, recipe: "platform" }, "Power the platform studio", "From the end of the trunk line in the annex."),
    later(3, feed(K::EvalReport, M::ProductStudio), "Send it the eval reports", "Over one of the bridges. They are few, so one bridge has plenty of room."),
    later(3, feed(K::App, M::ProductStudio), "Send it the apps", "Take them away from the shipping dock: a lift brings them up to the second floor, and a bridge across."),
    later(3, feed(K::Platform, M::ShipIt), "Ship a platform", "Put a shipping dock in the annex, next to the platform studio."),
    later(3, Ship, "Ship platforms", "A platform eats apps, so it is the app line that sets the pace. More compute makes most of it faster."),
    later(3, Pitch, "Pitch the Series C round", "Save up for it, then buy the pitch in Research."),
    // Series C: model 3.0, and the company as a product.
    later(4, own("data-center"), "Buy the data center", "South of the yard. A server in it gives twice the compute for the same power."),
    later(4, Train { model: "3.0" }, "Train model 3.0", "Agent suites and going public both need it."),
    later(4, StandIn { building: M::Server, area: "data-center" }, "Put servers in the data center", "Bring them power through a trunk line, which starts at the south wall of the hall."),
    later(4, stand(M::ComputeTrunk), "Bring their compute back", "A compute trunk line, from the data center to the hall."),
    later(4, stand(M::Coder), "Put a coder agent to work", "In a coder pod it writes code out of data, with nobody in the chair. Automate a Copilot office, or build one. It needs a data mine, power and compute."),
    later(4, Run { building: M::AiLab, recipe: "agentSuite" }, "Set an AI lab to agent suites", "One more AI lab, with Agent suite chosen in its panel. It trains model 3.0 on what a platform's customers type, and an agent suite comes out."),
    later(4, feed(K::Platform, M::AiLab), "Belt platforms into that AI lab", "Instead of shipping them. It needs power, and a lot of compute."),
    later(4, stand(M::Boardroom), "Build a boardroom", "It puts the whole range on the table, calls it a company and sells it on the spot. No shipping dock needed."),
    later(4, feed(K::AgentSuite, M::Boardroom), "Belt agent suites into the boardroom", "Straight from the AI lab that makes them."),
    later(4, feed(K::App, M::Boardroom), "Belt apps into the boardroom", "Split them: some for the platforms, some for the board."),
    later(4, feed(K::Feature, M::Boardroom), "Belt plain features into the boardroom", "Without AI in them, for once. A second studio keeps the two apart."),
    later(4, Ship, "Sell companies", "Each takes everything the factory makes. This is the time to rebuild it around model 3.0."),
    later(4, Pitch, "Go public", "Save up for it, then buy the pitch in Research. You will be thanked for your service."),
    // After the IPO: bigger buildings, and the benchmark. `after_ipo` goes on from there.
    later(5, own("campus-yard"), "Buy the campus yard", "Room for buildings that come by the hall, through the south gates of the office hall."),
    later(5, stand(M::TurbineHall), "Build a turbine hall", "Eight generators under one roof. It wants the coal of two mines."),
    later(5, stand(M::GpuHall), "Build a GPU hall", "Ten servers in one building. Plain compute lines carry less than it gives: use better ones."),
    later(5, Power { building: M::GpuHall }, "Power the GPU hall", "Straight from the turbine hall: it takes half of what that supplies."),
    later(5, stand(M::Swarm), "Build a coder hive", "Four coder agents in one building, on data, power and compute like any other."),
    later(5, Train { model: "4.0" }, "Train model 4.0", "The smartest model ever, until the next one. It will have a quirk."),
    later(5, Score { model: "4.0" }, "Put model 4.0 on the benchmark", "Run it in a coder pod or a hive that has everything it needs, at full speed for a minute."),
];
