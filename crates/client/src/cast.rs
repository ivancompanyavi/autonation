//! Everybody one can talk to, and every word they say.
//!
//! To give somebody lines, add a `Character` here or a `Talk` to one that is there:
//! - `at` says who they are on the street: a model of the library and which of the people on its card
//!   (`("row_cafe_people", 0)`), somebody of `row::POSTED` by name, or a stroller or founder by number. One
//!   character can have several places, one after the other, as the shops change.
//! - `talks` are tried from the top, and the first whose conditions all hold is the one they have.
//! - A question with no replies of its own leads back to the questions that are left. "Goodbye" is always there.
//!
//! The tests see to it that everybody on the street is somebody, has something to say in every round they are
//! there, and that it fits in the window.

use autonation_sim::jobs::JobStage::{Done, Offered, Ready, Underway};
use crate::people::FILES;
use crate::talk::Deed::{HandOver, TakeJob};
use crate::talk::If::{First, Job, Rounds, Step};
use crate::talk::Talk;
use crate::talk::Then::{Do, Say};
use crate::talk::Reply as Ask;

pub struct Character {
    /// never shown; kept in saves, so it stays the same
    pub id: &'static str,
    pub name: &'static str,
    /// what they are, after their name: "owner of Hire & Sons"
    pub role: &'static str,
    /// their model
    pub look: &'static str,
    pub at: &'static [(&'static str, usize)],
    pub talks: &'static [Talk],
}

/// Who has this place.
pub fn at(spot: (&str, usize)) -> &'static Character {
    CAST.iter().find(|c| c.at.contains(&spot)).unwrap_or_else(|| panic!("nobody is cast as {spot:?}"))
}

const JUNIOR: &str = FILES[0];
const GRADUATE: &str = FILES[1];
const INTERMEDIATE: &str = FILES[2];
const SENIOR: &str = FILES[3];
const MANAGER: &str = FILES[4];
const BARISTA: &str = FILES[5];
const FOUNDER: &str = FILES[6];

const AGENCY: &str = "agency";

pub static CAST: &[Character] = &[
    // ------------------------------------------------------------------ the Garage
    Character {
        id: "founder-plan",
        name: "Kenji",
        role: "co-founder, on the plan",
        look: FOUNDER,
        at: &[("founder", 0)],
        talks: &[
            Talk {
                when: &[Rounds(0, 0)],
                says: "Don't mind the whiteboard. It's the plan. The arrows are the parts we haven't worked out.",
                replies: &[
                    Ask("What is the plan?", Say("People write code, the code becomes features, we sell the features. Then we replace the people. I haven't told the people, so I wrote that part small.", &[])),
                    Ask("How long does our money last?", Say("On the chart? Forever. I drew it with the axis upside down for the investors, and now I find it soothing.", &[])),
                    Ask("What if it doesn't work?", Say("Then we say it was a research project. Nobody has ever been angry at a research project.", &[])),
                ],
            },
            Talk {
                when: &[Rounds(1, 2)],
                says: "The investors asked where the AI is. I pointed at the server and it blinked. They were very moved.",
                replies: &[
                    Ask("And is there any AI?", Say("There's a server and it's warm. In this market, that's a yes.", &[])),
                    Ask("How are the people taking it?", Say("Very well. I called the machine their copilot. Nobody asked who the pilot is.", &[])),
                ],
            },
            Talk {
                when: &[Rounds(3, 4)],
                says: "I've started writing the plan for the machines. They read it all, they agree with all of it, and then they do something else. It's just like having employees.",
                replies: &[
                    Ask("Do you miss the people?", Say("I kept a chair. Sometimes I ask it how its weekend was.", &[])),
                    Ask("Have you been across the avenue?", Say("Runway Row? Go while it still has humans in it. They'll talk to you for free, and some of them have work for us.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "We're public. The whiteboard is worth four million now, so I'm not allowed to wipe it. I write on the wall next to it.",
                replies: &[
                    Ask("What's the plan now?", Say("Number goes up. It fits on one line, and that's how you know it's a good plan.", &[])),
                    Ask("Are you happy?", Say("The dashboard says I am. I don't question the dashboard.", &[])),
                ],
            },
        ],
    },
    Character {
        id: "founder-rounds",
        name: "Walt",
        role: "co-founder, doing the rounds",
        look: SENIOR,
        at: &[("founder", 1)],
        talks: &[
            Talk {
                when: &[Rounds(0, 0)],
                says: "Morning. I'm walking the floor. It's how you lead people. Once we have people, I'll be excellent at it.",
                replies: &[
                    Ask("Any advice?", Say("Start with somewhere for juniors to come from and somewhere for them to sit. Everything else is belts.", &[])),
                    Ask("Is that your fourth coffee?", Say("It's the same one. I don't drink it. It makes me look like I'm between two important things.", &[])),
                ],
            },
            Talk {
                when: &[Rounds(1, 3)],
                says: "I've seen six of these booms. In the first one we put 'dot com' after the name. Now we put 'AI' before it. It's like getting dressed in the dark.",
                replies: &[
                    Ask("How did the others end?", Say("With good chairs, going cheap. That's where the office comes from.", &[])),
                    Ask("Should we slow down?", Say("Slow down? Son, nobody ever raised a round on brakes.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "Quiet, isn't it? I used to know everybody's name in here. Now they all have the same name and a version number.",
                replies: &[
                    Ask("Which one do you like best?", Say("The one that jams. It has character.", &[])),
                    Ask("You could retire.", Say("I did, in spring. Nobody noticed, so I came back.", &[])),
                ],
            },
        ],
    },
    // ------------------------------------------------------------------ Hire & Sons, whose job this is
    Character {
        id: "mr-hire",
        name: "Mr Hire",
        role: "owner of Hire & Sons",
        look: SENIOR,
        at: &[("mr-hire", 0)],
        talks: &[
            // ---- the job: automate the agency
            Talk {
                when: &[Job(AGENCY, Offered)],
                says: "You're {company}, from across the avenue. You automate things. My sons and I match people to jobs, and since your last model came out we get more applications in an hour than my father got in a year.",
                replies: &[
                    Ask("What do you need?", Say("Somebody has to go through them all, and I'm nearly out of sons. Build me a line in the back room: applications come in, people with a job go out. I'd start with {asks}.", &[
                        Ask("Who pays for the machines?", Say("I do. There's a budget, ninety-five years of it. Take a machine away and the money goes back in the tin.", &[
                            Ask("I'll do it.", Do(TakeJob(AGENCY), "Good. The door behind the desks is open. If a wall gets in your way, it's the only thing in here with a permanent position.")),
                        ])),
                        Ask("I'll do it.", Do(TakeJob(AGENCY), "Good. The door behind the desks is open. If a wall gets in your way, it's the only thing in here with a permanent position.")),
                    ])),
                    Ask("What happens to your sons?", Say("They'll be placed. We're an employment agency. If we can't find them something, what have we been doing here since my grandfather?", &[])),
                    Ask("Is there a hurry?", Say("None. The applications will wait. That's what applicants are trained for.", &[])),
                ],
            },
            Talk {
                when: &[Job(AGENCY, Underway), Step(AGENCY, 0)],
                says: "First things first: keep up. I need {asks}. How good they are, we'll see later. That's how my father hired me.",
                replies: &[
                    Ask("What goes where?", Say("Applications come in at the tray. The matching desk puts each one with a job card. What comes out goes in the out tray, and that's a person with a job.", &[])),
                    Ask("How is it going?", Say("The meter on the wall says: \"{does}.\" My eldest used to be the meter on the wall.", &[])),
                ],
            },
            Talk {
                when: &[Job(AGENCY, Underway), Step(AGENCY, 1)],
                says: "It's fast, I'll give you that. But employers are ringing me. We sent a man to the shipyard on Monday, and there is no such man.",
                replies: &[
                    Ask("How can that be?", Say("Some of those CVs are written by an AI, for people who don't exist. They look exactly like the real ones: same paper, same hobbies. You can't tell by looking. I want {asks}.", &[])),
                    Ask("How do I catch them?", Say("There's a screening bot that reads them all and pulls out the ones it doubts. Put it before the matching desk, and give the doubted ones the shredder.", &[
                        Ask("It says they're all excellent.", Say("Of course it does. A bot never doubts what its own model wrote. It's like asking me about my sons. Put an older model in it.", &[])),
                    ])),
                    Ask("How is it going?", Say("It's on the meter: \"{does}.\" The bad ones are the ones who don't exist. They never complain, I'll say that for them.", &[])),
                ],
            },
            Talk {
                when: &[Job(AGENCY, Underway), Step(AGENCY, 2)],
                says: "No more ghosts. But I looked in the shredder. There was a lighthouse keeper in there, and a woman with two degrees and a gap year. Real people.",
                replies: &[
                    Ask("Why were they shredded?", Say("The bot doubts anybody unusual. Honest people are unusual, so into the shredder they go. Stop that, and get me to {asks}.", &[])),
                    Ask("How can I tell who is real?", Say("The way we always did: ring their last boss. The phone is never wrong, but it's slow. Don't make it ring for everybody, only for the ones the bot doubts.", &[
                        Ask("And then?", Say("The real ones go back on the line, the others go in the shredder. It's nice to have a use for both.", &[])),
                    ])),
                    Ask("How is it going?", Say("The meter says: \"{does}.\" We'll get there.", &[])),
                ],
            },
            Talk {
                when: &[Job(AGENCY, Ready)],
                says: "I've been watching the out tray for a whole minute. Real people, real jobs, and nobody in the shredder who shouldn't be. My grandfather would have hated it.",
                replies: &[
                    Ask("Then let's sign.", Do(HandOver(AGENCY), "There. The agency is yours to run, and I'm the last man it ever placed. They've found me something: I'm to stand here and be an exhibit.")),
                    Ask("Let me tidy it up first.", Say("Take your time. I've cleared my diary. I've cleared everybody's diary.", &[])),
                ],
            },
            Talk {
                when: &[Job(AGENCY, Done)],
                says: "Mind the rope, please. I'm the Last Employer, 1931 to last week. Don't feed me.",
                replies: &[
                    Ask("How is the line doing?", Say("The meter says: \"{does}.\" It places people while I stand here. I did ask it for a job. It said I was unusual.", &[])),
                    Ask("Could it be better?", Say("You could always use less money, or less room. There's a medal in it, I hear. My sons never got one.", &[])),
                    Ask("And your sons?", Say("Placed, all three. One guards the shredder, one apologises to the lighthouse keeper, and one sells tickets to see me.", &[])),
                ],
            },
            // ---- before there is one
            Talk {
                when: &[Rounds(0, 0), First],
                says: "Hire & Sons, a position for everyone. I'm Hire. The sons are inside, being trained to be me.",
                replies: &[
                    Ask("What do you do here?", Say("We find people for people. A man comes in with nothing, we look him in the eye, and he goes out as a clerk. It takes about a quarter of an hour.", &[])),
                    Ask("I run the garage across the avenue.", Say("{company}? Then you'll want juniors. Everybody wants juniors. They cost nothing and they believe you.", &[])),
                    Ask("Do you ever get it wrong?", Say("Once. 1987. We placed a poet at a bank. The bank never recovered.", &[])),
                ],
            },
            Talk {
                when: &[Rounds(0, 1)],
                says: "Back again? We have lift operator, lamplighter, and assistant to the assistant. That last one has prospects.",
                replies: &[
                    Ask("How is business?", Say("Steady for ninety-five years. People will always need people. I've got it on the board there, in chalk, so it must be true.", &[])),
                    Ask("Aren't you worried about AI?", Say("My father worried about the typewriter. We placed four thousand typists.", &[])),
                ],
            },
            Talk {
                when: &[Rounds(2, 2)],
                says: "Odd week. Two hundred applications for lamplighter. All of them perfect, all of them passionate about lamps.",
                replies: &[
                    Ask("Isn't that good?", Say("I rang six of them. Nobody picked up. I've never known two hundred people without one bad telephone manner.", &[])),
                    Ask("Is that our doing?", Say("I'm not saying it is. I'm saying one of them thanked {company} in the hobbies.", &[])),
                ],
            },
            Talk {
                when: &[Rounds(3, 3)],
                says: "Forgive the boxes. After ninety-five years we're pleased to announce that nobody is needed. That's what the sign says. My youngest wrote it. He thought it was a slogan.",
                replies: &[
                    Ask("What happened?", Say("Employers let one AI write the adverts, and people let another AI answer them. They get on very well. Nobody ever turns up on Monday.", &[])),
                    Ask("Could {company} help?", Say("Perhaps you could. I'm clearing the back room, and when there's space for a machine or two, I'll have something to ask you.", &[])),
                    Ask("I'm sorry.", Say("Don't be. Be useful. That's what we tell everybody.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "It's a museum now. They kept me on for the door. 'Authentic', it says in the guide. I've got a contract, which makes me the rarest thing in there.",
                replies: &[
                    Ask("What do they show?", Say("An accountant, a stapler, a travel agent. At three o'clock a man sends a fax. Children scream.", &[])),
                    Ask("Do you miss it?", Say("I miss the quarter of an hour. When they'd just sat down, and could still have been anything.", &[])),
                ],
            },
        ],
    },
    Character {
        id: "hire-son",
        name: "Hire Junior",
        role: "the middle son",
        look: JUNIOR,
        at: &[("row_agency_people", 1), ("row_agency_closing", 1)],
        talks: &[
            Talk {
                when: &[Rounds(0, 2)],
                says: "Can I help you find a position? I found mine by being born.",
                replies: &[
                    Ask("What are you good at?", Say("Filing. I have eight cabinets. I've read three of them.", &[])),
                    Ask("Where is your father?", Say("At the door. He likes to look people in the eye. I like to look them in the file.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "I'm packing. This box is me, this one is my brothers, and the one in the skip is our five-year plan.",
                replies: &[Ask("Where will you go?", Say("I asked the agency. It said it had nothing for me. I was holding the telephone at both ends.", &[]))],
            },
        ],
    },
    Character {
        id: "jobseeker",
        name: "Nadia",
        role: "looking for a job",
        look: INTERMEDIATE,
        at: &[("row_agency_people", 0), ("row_agency_closing", 0), ("row_agency_ai", 0)],
        talks: &[
            Talk {
                when: &[Rounds(0, 2)],
                says: "'Manager, no experience required.' Finally, somebody honest about it.",
                replies: &[
                    Ask("What are you looking for?", Say("Something with a desk, a window, and no word on the card that ends in 'ninja'.", &[])),
                    Ask("{company} is hiring.", Say("I saw. 'Junior, five years of experience.' I'd have to have started at school.", &[])),
                ],
            },
            Talk {
                when: &[Rounds(3, 3)],
                says: "I'm on the bench. My CV was rejected in four milliseconds. I hadn't let go of the envelope.",
                replies: &[
                    Ask("What did it say?", Say("That my career wasn't linear. I took two years off to look after my mother. It has filed her as a competitor.", &[])),
                    Ask("Will you try again?", Say("I've written that I'm a lamp. The robots seem to like lamps.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "I come for the accountant. He looks so calm. That's what having a pension did to your face.",
                replies: &[Ask("Did you find a job?", Say("Yes, here. I'm 'visitor, human'. It's two hours a day, and I have to look nostalgic.", &[]))],
            },
        ],
    },
    // ------------------------------------------------------------------ The Daily Grind, then Lattency
    Character {
        id: "cafe-owner",
        name: "Dee",
        role: "owner of The Daily Grind",
        look: BARISTA,
        at: &[("row_cafe_people", 0), ("row_cafe_closing", 0)],
        talks: &[
            Talk {
                when: &[Rounds(0, 1)],
                says: "Coffee takes four minutes. People tell me that's slow. The coffee's thirty seconds. The other three and a half are me asking how you are.",
                replies: &[
                    Ask("How are you?", Say("Nobody's asked me that since 1993. I need to sit down.", &[])),
                    Ask("Could you go faster?", Say("Sure. I could also not know your name.", &[])),
                    Ask("What's good here?", Say("The chair by the window. The coffee's all right too.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "Last week. The new people make a coffee in forty milliseconds. I asked what the customer does with the time they save. They said 'scale'.",
                replies: &[
                    Ask("What will you do?", Say("They want my smile for the training data. I told them it takes four minutes.", &[])),
                    Ask("I'll miss this place.", Say("It'll miss you too. Take a spoon. They're buying them new, in a pack of ten thousand.", &[])),
                ],
            },
        ],
    },
    Character {
        id: "cafe-regular",
        name: "Oskar",
        role: "a regular",
        look: SENIOR,
        at: &[("row_cafe_people", 1), ("row_cafe_ai", 0)],
        talks: &[
            Talk {
                when: &[Rounds(0, 2)],
                says: "I've been writing a novel at this table for eleven years. I've finished four hundred coffees and the first chapter.",
                replies: &[
                    Ask("What is it about?", Say("A man who can't finish a novel. It's going very well, in the sense that it isn't.", &[])),
                    Ask("An AI could finish it for you.", Say("I tried. It finished it in a second. Then it asked if I'd like another ending. I had to go and lie down.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "Average wait, forty milliseconds. Average chat, zero. I've had nine coffees since you walked up, and I haven't enjoyed one of them.",
                replies: &[
                    Ask("How is the novel?", Say("I've nowhere to not write it. They took out the tables. Tables were 'low throughput'.", &[])),
                    Ask("Is the coffee any good?", Say("It's perfect. Every single one. It's horrible.", &[])),
                ],
            },
        ],
    },
    // ------------------------------------------------------------------ Dog-Eared Books
    Character {
        id: "bookseller",
        name: "Iris",
        role: "keeper of Dog-Eared Books",
        look: MANAGER,
        at: &[("row_books_people", 0), ("row_books_closing", 0)],
        talks: &[
            Talk {
                when: &[Rounds(0, 0)],
                says: "Careful, that pile is holding up the shop. If you want something in particular, don't. Look for something else, and you'll find it.",
                replies: &[
                    Ask("What would you recommend?", Say("The whale one. It's long, it's strange, and nobody has ever finished it to please an investor.", &[])),
                    Ask("How do you find anything?", Say("I ask the cat. She's asleep on it.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "Everything must go. A company bought the whole shop to read it. I was so happy, until they started cutting off the spines to go faster.",
                replies: &[
                    Ask("Who bought it?", Say("They wouldn't say. They paid by the word. I put the long Russian one on the scales twice.", &[])),
                    Ask("What happens to the cat?", Say("She was the only asset they couldn't value. She's coming home with me.", &[])),
                ],
            },
        ],
    },
    Character {
        id: "reader",
        name: "Tom",
        role: "who has read half the shop",
        look: JUNIOR,
        at: &[("row_books_people", 1), ("row_books_closing", 1)],
        talks: &[
            Talk {
                when: &[Rounds(0, 0)],
                says: "Shh. I'm at the part where the machine becomes self-aware. It's a comedy.",
                replies: &[Ask("How does it end?", Say("With a meeting. They always do.", &[]))],
            },
            Talk {
                when: &[],
                says: "I asked for a summary of the last chapter, to save time. It was a good summary. It wasn't of this book.",
                replies: &[Ask("Did you tell it?", Say("It said I had the wrong edition of the author.", &[]))],
            },
        ],
    },
    // ------------------------------------------------------------------ Grandma's Crumbs
    Character {
        id: "baker",
        name: "Grandma's Grandson",
        role: "baker at Grandma's Crumbs",
        look: BARISTA,
        at: &[("row_bakery_people", 0), ("row_bakery_closing", 0)],
        talks: &[
            Talk {
                when: &[Rounds(0, 2)],
                says: "I get up at three. The dough gets up at five. We've never discussed it, but I think it respects me.",
                replies: &[
                    Ask("What's the secret?", Say("Butter, and not telling anybody it's butter.", &[])),
                    Ask("Is there really a grandma?", Say("Upstairs. She tastes everything and says it's not as good as hers. That's our quality department.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "We've been acquired! They're keeping the name, the recipe and the smell. They have a machine for the smell. They don't need the bread, it turns out.",
                replies: &[
                    Ask("What about Grandma?", Say("They offered her a role as a brand. She asked if a brand has to get up at three. She's thinking about it.", &[])),
                    Ask("Congratulations, I think?", Say("Thank you, I think. I got shares. You can't butter them, I've checked.", &[])),
                ],
            },
        ],
    },
    Character {
        id: "bakery-customer",
        name: "Priya",
        role: "having a bun",
        look: GRADUATE,
        at: &[("row_bakery_people", 1)],
        talks: &[
            Talk {
                when: &[Rounds(0, 1)],
                says: "This is my lunch hour. It's called that because it used to be an hour.",
                replies: &[Ask("What do you do?", Say("I make slides about what other people do. If I stopped, nobody would know what anybody does. Including me.", &[]))],
            },
            Talk {
                when: &[],
                says: "My assistant booked me this bun, reviewed it, and wrote to the baker that I'd loved it. I haven't bitten it yet.",
                replies: &[Ask("Is it good?", Say("Apparently it was unforgettable.", &[]))],
            },
        ],
    },
    // ------------------------------------------------------------------ First Savings & Patience
    Character {
        id: "teller",
        name: "Mrs Pound",
        role: "teller at First Savings & Patience",
        look: MANAGER,
        at: &[("row_bank_people", 0), ("row_bank_closing", 0)],
        talks: &[
            Talk {
                when: &[Rounds(0, 1)],
                says: "First Savings & Patience. Slowly but solvently, that's us. How may I help you, dear?",
                replies: &[
                    Ask("I'd like a loan for a start-up.", Say("Certainly. What does it make? ... No, dear. What does it make in money?", &[])),
                    Ask("What interest do you pay?", Say("Two per cent, and I remember your birthday.", &[])),
                ],
            },
            Talk {
                when: &[Rounds(2, 3)],
                says: "A young man asked me to put his savings into something called 'compute'. I asked him where it was. He pointed up.",
                replies: &[
                    Ask("What did you do?", Say("I gave him a leaflet about bricks.", &[])),
                    Ask("Is the bank safe?", Say("The door is a foot thick. It's the other side I worry about: the side with the ideas.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "The vault is empty, dear. Not robbed. Invested. It's much the same, but there's a brochure.",
                replies: &[
                    Ask("Who is moving in?", Say("Runway Capital. They give away money and call it work. I collected it for forty years, and they called me overhead.", &[])),
                    Ask("Can I still open an account?", Say("You can have the pen. I've unchained it. It was the only thing in here with any commitment.", &[])),
                ],
            },
        ],
    },
    Character {
        id: "saver",
        name: "Bernard",
        role: "next in line",
        look: SENIOR,
        at: &[("row_bank_people", 1), ("row_bank_closing", 1)],
        talks: &[
            Talk {
                when: &[Rounds(0, 3)],
                says: "I'm next. There's nobody in front of me, but there's a rope, so I follow the rope.",
                replies: &[Ask("What are you waiting for?", Say("I had it when I came in. Somewhere around the second bend, I began to enjoy the queue.", &[]))],
            },
            Talk {
                when: &[],
                says: "They told me my savings have a story now. In my day they had a number.",
                replies: &[Ask("What is the story?", Say("It's one of those where you have to wait for the sequel.", &[]))],
            },
        ],
    },
    // ------------------------------------------------------------------ Sweat Equity, the gym
    Character {
        id: "trainer",
        name: "Coach Marge",
        role: "trainer at Sweat Equity",
        look: MANAGER,
        at: &[("row_gym_people", 1), ("row_gym_closing", 0)],
        talks: &[
            Talk {
                when: &[Rounds(0, 0)],
                says: "You! Garage person! When did you last lift something that wasn't a laptop?",
                replies: &[
                    Ask("I carried a server once.", Say("Uphill? No? Then you moved it. Lifting is when it hurts and there's no deadline.", &[])),
                    Ask("Do you have an app?", Say("I have a whistle. It has never needed an update.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "All weights must go. Turns out leg day is a firmware update now. Take a dumbbell. Take two, or you'll walk in circles.",
                replies: &[
                    Ask("Who takes over?", Say("Robots. They come in to lie on the benches and charge. No pain, no gain, no nothing. They don't even grunt.", &[])),
                    Ask("What will you do?", Say("I'm going to teach the robots posture. Have you seen how they stand? It's disgusting.", &[])),
                ],
            },
        ],
    },
    Character {
        id: "runner",
        name: "Leo",
        role: "getting nowhere, fast",
        look: FOUNDER,
        at: &[("row_gym_people", 0), ("row_gym_closing", 1), ("row_gym_ai", 0)],
        talks: &[
            Talk {
                when: &[Rounds(0, 0)],
                says: "I've run ... four hundred miles ... on this thing. I've never ... been further than ... this window.",
                replies: &[Ask("Then why do it?", Say("My start-up is the same ... but here ... I can see the miles.", &[]))],
            },
            Talk {
                when: &[Rounds(1, 1)],
                says: "They sold my treadmill. I went outside and ran on the ground. Did you know it's free? Somebody should fix that.",
                replies: &[Ask("Was it better?", Say("Things came past. Trees, mostly. I didn't know where to look.", &[]))],
            },
            Talk {
                when: &[],
                says: "That robot has been on the treadmill since spring. It isn't training. It's stuck, and nobody wants to be the one to say so.",
                replies: &[
                    Ask("Couldn't you unplug it?", Say("It's their fittest member. It's on the poster.", &[])),
                    Ask("Do you still run?", Say("Only from meetings.", &[])),
                ],
            },
        ],
    },
    // ------------------------------------------------------------------ Suds & Duds, the launderette
    Character {
        id: "launderer",
        name: "Rosa",
        role: "owner of Suds & Duds",
        look: INTERMEDIATE,
        at: &[("row_laundry_people", 0), ("row_laundry_closing", 0)],
        talks: &[
            Talk {
                when: &[Rounds(0, 1)],
                says: "We've seen your underwear. We don't judge. It says so on the wall, because my husband judges.",
                replies: &[
                    Ask("I've lost a sock.", Say("Look on the board. There are sixty-one, and every one of them is single. I introduce them to each other sometimes.", &[])),
                    Ask("How is business?", Say("People get dirty. It's a good, honest market. I've never had to explain it to anybody.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "Somebody wants the shop for its plumbing. Not the machines, not the customers. The pipes. They have computers that get hot.",
                replies: &[
                    Ask("Computers, in a launderette?", Say("They'll dry the shirts with the warm air. 'Laundry dried by inference.' I asked who folds. They wrote it down as a risk.", &[])),
                    Ask("What about the lost socks?", Say("They come with the lease. I made them sign for each one.", &[])),
                ],
            },
        ],
    },
    Character {
        id: "washer",
        name: "Felix",
        role: "waiting for his shirts",
        look: JUNIOR,
        at: &[("row_laundry_people", 1), ("row_laundry_closing", 1), ("row_laundry_ai", 0)],
        talks: &[
            Talk {
                when: &[Rounds(0, 2)],
                says: "Eleven more minutes. I like it here. It's the only place where something goes round and round and comes out better.",
                replies: &[Ask("You should see our office.", Say("Does it come out better?", &[]))],
            },
            Talk {
                when: &[],
                says: "My shirts are being dried by a language model. They're warm. They're also, the ticket says, 'confidently ironed'.",
                replies: &[
                    Ask("Are they ironed?", Say("No. But you should hear it describe them.", &[])),
                    Ask("What does it cost?", Say("Nothing, if I agree to let them read the labels.", &[])),
                ],
            },
        ],
    },
    // ------------------------------------------------------------------ Paws for Thought
    Character {
        id: "pet-keeper",
        name: "Hattie",
        role: "owner of Paws for Thought",
        look: GRADUATE,
        at: &[("row_pets_people", 0), ("row_pets_closing", 0)],
        talks: &[
            Talk {
                when: &[Rounds(0, 1)],
                says: "Don't choose one. Sit down and wait. The one that chews your shoe has chosen you.",
                replies: &[
                    Ask("Does the parrot talk?", Say("Not to me. He repeats what he's heard most and has no idea what it means. People find it uncanny.", &[])),
                    Ask("How much is a puppy?", Say("About fifteen years. The money is separate.", &[])),
                ],
            },
            Talk {
                when: &[Rounds(2, 3)],
                says: "A gentleman offered to buy my parrot. He said it was a very early language model.",
                replies: &[
                    Ask("Did you sell him?", Say("The parrot said 'Great question!' and the man nearly cried. No, I didn't.", &[])),
                    Ask("How are the puppies?", Say("Somebody asked me for one with an off switch. I showed him a cushion.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "All homed, every one. I checked the homes. The new tenant's dogs come in a box, and you can cancel them.",
                replies: &[
                    Ask("What's wrong with that?", Say("Nothing. They're very good boys. It says so on the invoice, every month.", &[])),
                    Ask("And the parrot?", Say("He's raised a seed round. I'm so proud I could scream.", &[])),
                ],
            },
        ],
    },
    Character {
        id: "dog-person",
        name: "Yusuf",
        role: "wants a dog",
        look: BARISTA,
        at: &[("row_pets_people", 1), ("row_pets_closing", 1), ("row_pets_ai", 0)],
        talks: &[
            Talk {
                when: &[Rounds(0, 3)],
                says: "I come every day to look at the puppies. My landlord says no pets. He didn't say no looking.",
                replies: &[Ask("Which one is yours?", Say("The one that's asleep on the other one. I've named her Friday. She doesn't know.", &[]))],
            },
            Talk {
                when: &[Rounds(4, 4)],
                says: "The pen is empty. Somebody adopted Friday. I hope they have a sofa.",
                replies: &[Ask("Was it you?", Say("...I moved house. Don't tell the landlord. She's asleep on his coat.", &[]))],
            },
            Talk {
                when: &[],
                says: "Good Boy 2.0. It fetches, it returns, it never chews. I threw it a ball and it sent me a receipt.",
                replies: &[
                    Ask("Will you get one?", Say("I have Friday at home. Yesterday she ate a router. That's what I call a good girl.", &[])),
                ],
            },
        ],
    },
    // ------------------------------------------------------------------ the square
    Character {
        id: "receptionist",
        name: "Colette",
        role: "reception at the Accelerator",
        look: INTERMEDIATE,
        at: &[("row_accelerator_humans", 0)],
        talks: &[Talk {
            when: &[],
            says: "Welcome to the Accelerator. Do you have an appointment, an idea, or just the hoodie?",
            replies: &[
                Ask("What do you accelerate?", Say("Mostly the bit before it goes wrong. It's much more efficient. People used to need years.", &[])),
                Ask("How do I get in?", Say("Say what you do in one sentence. If I understand it, you're too early. If nobody does, you're in the autumn batch.", &[])),
                Ask("Do you like it here?", Say("They told me the front desk will always be a person. They told me that in writing, and then they automated the writing.", &[])),
            ],
        }],
    },
    Character {
        id: "pitcher",
        name: "Bram",
        role: "pitching, on the stage",
        look: FOUNDER,
        at: &[("square_stage", 0)],
        talks: &[
            Talk {
                when: &[Rounds(0, 2)],
                says: "We're the Uber of umbrellas! ... Too much? I've also got the umbrella of Ubers. That one's more of a feeling.",
                replies: &[
                    Ask("What problem does it solve?", Say("Rain! And if there's no rain, we solve that too.", &[])),
                    Ask("How many customers do you have?", Say("Pre-customer. It keeps the numbers clean.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "Same umbrella, but now it's agentic. It decides for itself whether to open.",
                replies: &[
                    Ask("Does it open?", Say("It writes you a very thoughtful message about why it didn't.", &[])),
                    Ask("Did you raise anything?", Say("Eleven million. I've also raised my voice. The second one was harder.", &[])),
                ],
            },
        ],
    },
    Character {
        id: "farmer",
        name: "Greta",
        role: "at the farmers' market",
        look: MANAGER,
        at: &[("square_stall_people", 0)],
        talks: &[Talk {
            when: &[],
            says: "Tomatoes. They're red, they're round, and there's no version two.",
            replies: &[
                Ask("Are they organic?", Say("They're tomatoes. They were organic before there was a word for it.", &[])),
                Ask("Do you deliver?", Say("I'm standing here. That's the delivery.", &[])),
            ],
        }],
    },
    Character {
        id: "taco-cook",
        name: "Chuy",
        role: "at the taco truck",
        look: BARISTA,
        at: &[("vehicle_taco_truck", 0)],
        talks: &[
            Talk {
                when: &[Rounds(0, 1)],
                says: "Two kinds: the good one and the one that hurts. Founders always order the one that hurts, and then they pitch me something.",
                replies: &[
                    Ask("The one that hurts, please.", Say("Of course. What's your start-up, and when did you last sleep? The napkins are free.", &[])),
                    Ask("Any good ideas lately?", Say("One wanted to put a taco on the blockchain. I said, 'It already has layers.' He gave me a card.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "A man filmed my hands all day. For 'research'. He tipped very well. Now I think about it, too well.",
                replies: &[
                    Ask("They're training a robot on you.", Say("Good luck to it. I burn myself every day at ten past one. I hope they taught it that.", &[])),
                    Ask("What will you do?", Say("Eat somebody else's tacos, for once. If there's a somebody.", &[])),
                ],
            },
        ],
    },
    // ------------------------------------------------------------------ people who walk by
    Character {
        id: "stroller-dana",
        name: "Dana",
        role: "on the way to work",
        look: MANAGER,
        at: &[("stroller", 0)],
        talks: &[
            Talk {
                when: &[Rounds(0, 2)],
                says: "Can't stop. Well, I've stopped. I have a stand-up in four minutes, and it lasts an hour, so we all sit.",
                replies: &[Ask("What do you work on?", Say("Alignment. Not that kind. I move the boxes on the slide until they line up.", &[]))],
            },
            Talk {
                when: &[Rounds(3, 4)],
                says: "I'm walking to work. There isn't any, but the walk was the best part, so I kept it.",
                replies: &[Ask("What happened to your job?", Say("It was given to an agent. It does it at night, in nine seconds, and puts it in a folder nobody opens. So nothing's changed, really.", &[]))],
            },
            Talk {
                when: &[],
                says: "You're a person! Sorry. I've been round this street six times today, and you're the first one who blinked.",
                replies: &[
                    Ask("Where is everybody?", Say("Inside, being efficient. Or they are the inside now. I've stopped reading the leaflets.", &[])),
                    Ask("Why do you stay?", Say("Somebody has to be the foot traffic. I'm in the street's annual report. I'm a whole bar.", &[])),
                ],
            },
        ],
    },
    Character {
        id: "stroller-milo",
        name: "Milo",
        role: "first day at a start-up",
        look: JUNIOR,
        at: &[("stroller", 1)],
        talks: &[
            Talk {
                when: &[Rounds(0, 1)],
                says: "It's my first day! They said I'll wear many hats. I bought a hat.",
                replies: &[Ask("What's the job?", Say("I'm Head of Things. There are two of us, and the other one is Things.", &[]))],
            },
            Talk {
                when: &[Rounds(2, 3)],
                says: "It's my first day again! It's my fourth start-up. I'm getting very good at first days.",
                replies: &[Ask("What about second days?", Say("I've read about them.", &[]))],
            },
            Talk {
                when: &[],
                says: "I'm a human in the loop now. I press 'approve'. Yesterday I leaned on it by accident and we launched in Brazil.",
                replies: &[Ask("Is there a 'reject' button?", Say("There's a picture of one.", &[]))],
            },
        ],
    },
    Character {
        id: "stroller-ada",
        name: "Ada",
        role: "out for some air",
        look: INTERMEDIATE,
        at: &[("stroller", 2)],
        talks: &[
            Talk {
                when: &[Rounds(0, 1)],
                says: "I'm on a walk to clear my head. I found a bug, it's in my own code, and I'm letting it think about what it's done.",
                replies: &[Ask("Did that ever work?", Say("Every time. I come back, and I'm the one who's sorry.", &[]))],
            },
            Talk {
                when: &[],
                says: "All my tests are green. I didn't write any tests. I'm walking until I feel better about it.",
                replies: &[
                    Ask("Who wrote them?", Say("The same model that wrote the code. It gave itself full marks and left itself a nice comment.", &[])),
                    Ask("What would you do?", Say("Have somebody else check it. An older model, or an older person. Anybody who isn't its best friend.", &[])),
                ],
            },
        ],
    },
    Character {
        id: "stroller-sven",
        name: "Sven",
        role: "an investor, just looking",
        look: SENIOR,
        at: &[("stroller", 3)],
        talks: &[
            Talk {
                when: &[Rounds(0, 0)],
                says: "I invest in people. And in chairs. If the people don't work out, there are always the chairs.",
                replies: &[
                    Ask("Would you invest in {company}?", Say("I love it. I love it so much that I'm going to wait until somebody else does it first.", &[])),
                    Ask("What do you look for?", Say("A founder who listens. Then I tell them not to.", &[])),
                ],
            },
            Talk {
                when: &[Rounds(1, 1)],
                says: "{company}! I always believed in you. I was going to write. How is it, being obvious?",
                replies: &[Ask("You said you'd wait.", Say("I did wait. That was my contribution.", &[]))],
            },
            Talk {
                when: &[],
                says: "I've been replaced by a coin. It has a better record, and it doesn't ask for a board seat.",
                replies: &[Ask("Heads or tails?", Say("It says it'll circle back.", &[]))],
            },
        ],
    },
    Character {
        id: "stroller-june",
        name: "June",
        role: "who has lived here since before",
        look: GRADUATE,
        at: &[("stroller", 4)],
        talks: &[
            Talk {
                when: &[Rounds(0, 1)],
                says: "You're from the garage, aren't you? I can hear it at night. It hums. My baby sleeps better, so I'm not complaining.",
                replies: &[Ask("What's the street like?", Say("Everybody knows everybody. If you want to know anything, ask Dee at the cafe. If you don't want to, ask her anyway.", &[]))],
            },
            Talk {
                when: &[],
                says: "The street party is a summit now. I made a cake. They asked me who the cake was for, as in, which segment.",
                replies: &[Ask("What did you say?", Say("I said 'people who like cake'. They're running a survey.", &[]))],
            },
        ],
    },
    Character {
        id: "stroller-abel",
        name: "Abel",
        role: "between two jobs",
        look: BARISTA,
        at: &[("stroller", 5)],
        talks: &[Talk {
            when: &[],
            says: "I'm between jobs. One on each side of the street, actually. I do mornings there and evenings there.",
            replies: &[Ask("And in between?", Say("This. This is my whole social life. Hello.", &[]))],
        }],
    },
    Character {
        id: "stroller-wren",
        name: "Wren",
        role: "with a laptop and no table",
        look: GRADUATE,
        at: &[("stroller", 7)],
        talks: &[Talk {
            when: &[],
            says: "I'm a digital nomad. I've been to thirty countries, and I've seen the inside of thirty cafes.",
            replies: &[Ask("What do you do?", Say("I write about how to work from anywhere. I've never found out what the work is.", &[]))],
        }],
    },
    Character {
        id: "stroller-hugo",
        name: "Hugo",
        role: "thinking out loud",
        look: FOUNDER,
        at: &[("stroller", 6)],
        talks: &[Talk {
            when: &[],
            says: "What if it was like a bench, but online? ... Sorry. I say them as they come. My therapist gets five per cent.",
            replies: &[
                Ask("Why would anybody want that?", Say("That's what they said about the bench.", &[])),
                Ask("Had any good ones?", Say("Sleep, but as a subscription. My mother says I'm behind on the payments.", &[])),
            ],
        }],
    },
];
