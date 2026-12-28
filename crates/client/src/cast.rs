//! Everybody one can talk to, and every word they say.
//!
//! To give somebody lines, add a `Character` here or a `Talk` to one that is there:
//! - `at` says who they are on the street: a model of the library and which of the people on its card
//!   (`("row_cafe_people", 0)`), somebody of `row::POSTED` by name, or a stroller or founder by number. One
//!   character can have several places, one after the other, as the shops change.
//! - `talks` are tried from the top, and the first whose conditions all hold is the one they have.
//! - A question with no replies of its own leads back to the questions that are left. "Goodbye" is always there.
//!
//! How they talk (Ivan, 2026-12-23: some lines made no sense to a player):
//! - Everybody can be met for the first time in any round, so every talk stands on its own: it says who they are
//!   or what is going on, and leans on nothing they said in an earlier round.
//! - An answer answers the question first, and then may be funny. The questions of a talk can be asked in any
//!   order, so no answer needs another one.
//! - Plain words. No joke that only works for who knows an English idiom or the jargon of start-ups.
//! - It is true: of what the player sees there in that round, of who they look like, and of what the game does.
//! - A job is offered in the first conversation. Whoever has one to agree on (`Do`) right now gets an exclamation
//!   mark over their head (`talk::mark`).
//!
//! The tests see to it that everybody on the street is somebody, has something to say in every round they are
//! there, and that it fits in the window.

use autonation_sim::jobs::JobStage::{Done, Offered, Ready, Underway};
use crate::people::FILES;
use crate::talk::Deed::{HandOver, TakeJob};
use crate::talk::If::{First, Job, Rounds, Step, Tenant};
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

/// Other looks for Mr Hire, to compare (`--look=<name>`, or `look=` with a viewpoint): photographed people, made by
/// `crates/game3d/models/rocketbox.py`. Only the one asked for is loaded.
pub const AUDITIONS: [(&str, &str); 3] =
    [("tweed", "models/person_hire_tweed.gltf"), ("waistcoat", "models/person_hire_waistcoat.gltf"), ("tie", "models/person_hire_tie.gltf")];

/// The model of who has this place, when Mr Hire tries on the look of this name.
pub fn look(spot: (&str, usize), audition: Option<&str>) -> &'static str {
    let who = at(spot);
    let other = AUDITIONS.iter().find(|(name, _)| who.id == "mr-hire" && Some(*name) == audition);
    other.map_or(who.look, |(_, file)| file)
}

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
                when: &[Rounds(3, 5), Job(AGENCY, Offered)],
                says: "An old man from across the avenue was at the gate, looking for you. Mr Hire, from the employment agency on Runway Row. I think he has work for us.",
                replies: &[
                    Ask("What kind of work?", Say("He has too many applications and not enough sons. He wants a machine for it. Go and ask him, he's always at his door.", &[])),
                    Ask("Can't you go?", Say("I would, but somebody has to stand next to the whiteboard.", &[])),
                ],
            },
            Talk {
                when: &[Rounds(0, 0)],
                says: "Don't mind the whiteboard. It's the plan. The arrows are the parts we haven't worked out.",
                replies: &[
                    Ask("What is the plan?", Say("Clients ask for features, people make them, clients pay for them. Then we replace the people. I haven't told the people yet, so I wrote that part very small.", &[])),
                    Ask("How long does our money last?", Say("On my chart, forever. In the bank, not quite so long. I prefer the chart.", &[])),
                    Ask("What if it doesn't work?", Say("Then we say it was a research project. Nobody has ever been angry at a research project.", &[])),
                ],
            },
            Talk {
                when: &[Rounds(1, 2)],
                says: "The investors came and asked to see the AI. I showed them the server. A little light blinked, and they gave us more money.",
                replies: &[
                    Ask("Is it really that easy?", Say("One light, one round of funding. I've ordered a second light.", &[])),
                    Ask("How are the people taking it?", Say("Very well. I told them the machine is their copilot. Nobody has asked who the pilot will be.", &[])),
                ],
            },
            Talk {
                when: &[Rounds(3, 4)],
                says: "I write the plan for the machines now. They read all of it, they agree with all of it, and then they do something else. It's just like having employees.",
                replies: &[
                    Ask("Do you miss the people?", Say("I kept one of their chairs. On Mondays I ask it how its weekend was.", &[])),
                    Ask("What's next?", Say("More machines. Then a machine that looks after the machines. After that I think we can go home.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "We're on the stock market now. The lawyers say my whiteboard is a historic document, so I can't wipe it. I write on the wall next to it.",
                replies: &[
                    Ask("What's the plan now?", Say("The share price goes up. That's all of it. The old plan needed arrows.", &[])),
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
                says: "Morning. I'm walking round to see how everybody is doing. It's what leaders do. Once we have some people, I'll be excellent at it.",
                replies: &[
                    Ask("Any advice?", Say("Listen to the client first. Reception takes the request, the product department writes it down, the design studio draws it, and then an office builds it. Hire somebody for each of them, or they are just rooms.", &[])),
                    Ask("Is that your fourth coffee?", Say("It's still the first one. I never drink it. I carry it so that I look busy.", &[])),
                ],
            },
            Talk {
                when: &[Rounds(1, 3)],
                says: "This is my sixth tech boom. In the first one, companies put 'dot com' after their name and got rich. Now they put 'AI' in front of it.",
                replies: &[
                    Ask("How did the others end?", Say("With an auction. That's where our office chairs come from.", &[])),
                    Ask("Should we slow down?", Say("No investor has ever paid anybody to slow down.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "Quiet, isn't it? I used to know everybody's name in here. Now they're all called Agent, and they have a number.",
                replies: &[
                    Ask("Which one do you like best?", Say("The one that keeps jamming. It reminds me of the people.", &[])),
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
            Talk {
                when: &[Job(AGENCY, Offered)],
                says: "You're from {company}, aren't you? I'm Hire. This is my employment agency, and I have a job for you. Everybody lets an AI write their applications now. They come in faster than my three sons can read them.",
                replies: &[
                    Ask("What do you need?", Say("A line of machines in my back room. Applications come in at one end, and people with a job go out at the other. To begin with, I'd like {asks}.", &[])),
                    Ask("What do we get for it?", Say("I pay for all the machines you put in there. When it does what I need, I sign, and from then on the agency pays you every minute. It also teaches your own reviewers to work faster.", &[])),
                    Ask("I'll do it.", Do(TakeJob(AGENCY), "Good. The door to the back room is behind the desks, and it's open now. Take your time. The applications aren't going anywhere.")),
                ],
            },
            Talk {
                when: &[Job(AGENCY, Underway), Step(AGENCY, 0)],
                says: "First things first: it has to keep up. I need {asks}. Whether they're any good, we'll see later. That's how my father hired me.",
                replies: &[
                    Ask("What goes where?", Say("Applications arrive in the in tray, and job cards come from the wall. A matching desk puts one of each together. That makes a person with a job, and they go in the out tray.", &[])),
                    Ask("How is it going?", Say("The meter on the wall says: \"{does}.\" My eldest used to shout that number from the back.", &[])),
                ],
            },
            Talk {
                when: &[Job(AGENCY, Underway), Step(AGENCY, 1)],
                says: "It's fast, I'll give you that. But employers are ringing me. On Monday we sent a welder to the shipyard, and the welder doesn't exist.",
                replies: &[
                    Ask("How can he not exist?", Say("An AI made him up, with a CV and hobbies. On paper you can't tell those people from the real ones. I can't send employers somebody who isn't there. I want {asks}.", &[])),
                    Ask("How do I catch them?", Say("Put a screening bot in front of the matching desk. It reads every application and takes out the ones it doubts. Send those to the shredder.", &[
                        Ask("It says they're all excellent.", Say("Then it runs the same model that wrote them, and nobody finds fault with their own writing. Give it an older model.", &[])),
                    ])),
                    Ask("How is it going?", Say("The meter on the wall says: \"{does}.\" The ones who don't exist never complain, I'll say that for them.", &[])),
                ],
            },
            Talk {
                when: &[Job(AGENCY, Underway), Step(AGENCY, 2)],
                says: "No more invented people. But I looked in the shredder, and there were real ones in it. A lighthouse keeper. A woman who took a year off for her mother. We threw them away.",
                replies: &[
                    Ask("Why were they shredded?", Say("The bot doubts anybody unusual, and real people are unusual. If we stop throwing them away, we can place more of them. I want {asks}.", &[])),
                    Ask("How can I tell who is real?", Say("Ring their last boss, as we always did. A reference phone is never wrong, but it's slow. So let it ring only for the people the bot doubts.", &[
                        Ask("And then?", Say("The real ones go back on the belt to the matching desk. The invented ones go in the shredder.", &[])),
                    ])),
                    Ask("How is it going?", Say("The meter on the wall says: \"{does}.\" We'll get there.", &[])),
                ],
            },
            Talk {
                when: &[Job(AGENCY, Ready)],
                says: "I've watched the out tray for a whole minute. Real people, real jobs, and fast. It does everything I asked for. My grandfather would have hated it. Shall we sign?",
                replies: &[
                    Ask("Then let's sign.", Do(HandOver(AGENCY), "There, signed. The agency runs without us now. They're making the shop into a museum of jobs, and I'm part of the collection. I just have to stand here.")),
                    Ask("Let me tidy it up first.", Say("Take your time. My diary is empty. The machine does my diary too.", &[])),
                ],
            },
            Talk {
                when: &[Job(AGENCY, Done)],
                says: "Welcome to the Museum of Jobs. I'm the last employer. I used to work here, and now people come to look at me.",
                replies: &[
                    Ask("How is the line doing?", Say("The meter on the wall says: \"{does}.\" I asked it to find me a job as well. It said I was unusual.", &[])),
                    Ask("Could it be better?", Say("You could always do it with less money, or in less room. I'm told there's a medal in it.", &[])),
                    Ask("And your sons?", Say("They all found a job. One sells the tickets, one dusts the exhibits, and one comes on Sundays to look at me.", &[])),
                ],
            },
            Talk {
                when: &[Rounds(0, 1), First],
                says: "Hire & Sons, a job for everyone. I'm Hire. My sons are inside, learning to be me.",
                replies: &[
                    Ask("What do you do here?", Say("We find jobs for people. Somebody comes in with nothing, we talk for a quarter of an hour, and they leave as a clerk.", &[
                        Ask("Can I hire somebody from you?", Say("From your own building. Open its panel and pick who you want, and they start at once. You pay me once, and they stay. The dear ones work faster, that's all the difference.", &[])),
                    ])),
                    Ask("I run the garage across the avenue.", Say("{company}? Then you'll want juniors. Everybody wants juniors. They cost little, and they believe what you tell them.", &[])),
                    Ask("Do you ever get it wrong?", Say("Once, in 1987. We sent a poet to work in a bank. The bank closed, but its letters were beautiful.", &[])),
                ],
            },
            Talk {
                when: &[Rounds(0, 1)],
                says: "Back again? Today I have jobs for a lift operator, a lamplighter, and an assistant to an assistant.",
                replies: &[
                    Ask("How is business?", Say("Steady. We've been here for ninety-five years, and people have always needed people. I can't see that changing.", &[])),
                    Ask("Aren't you worried about AI?", Say("My father was worried about the typewriter. Then we found jobs for four thousand typists.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "It's a strange week. Two hundred people want to be a lamplighter. All their letters are perfect, and they've all loved lamps since they were children.",
                replies: &[
                    Ask("Isn't that good?", Say("I rang six of them. The numbers don't exist. I'm beginning to wonder about the people.", &[])),
                    Ask("Is that our doing?", Say("I'm not saying it is. But one of the letters ends with 'Written with {company}'.", &[])),
                ],
            },
        ],
    },
    Character {
        id: "hire-son",
        name: "Hire Junior",
        role: "one of the sons",
        look: JUNIOR,
        at: &[("row_agency_people", 1), ("row_agency_closing", 1)],
        talks: &[
            Talk {
                when: &[Tenant(AGENCY, 0)],
                says: "Can I help you find a job? I found mine by being born.",
                replies: &[
                    Ask("What are you good at?", Say("Filing. I've filled eight cabinets. Please don't ask me to find anything in them.", &[])),
                    Ask("Where is your father?", Say("At the front door. He says you can tell everything about a person by looking them in the eye. He's very short-sighted.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "I'm packing. Your machines in the back room are going to do my job, so I'm putting the rest of it in this box.",
                replies: &[
                    Ask("Where will you go?", Say("I asked an employment agency. It was us. I told myself we'd be in touch.", &[])),
                ],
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
                when: &[Tenant(AGENCY, 0)],
                says: "Look at this card: 'Manager wanted, no experience required.' At last, an honest one.",
                replies: &[
                    Ask("What are you looking for?", Say("Something with a desk and a window, where nobody calls me a 'ninja'.", &[])),
                    Ask("{company} is hiring.", Say("I saw your advert. A junior, with ten years of experience. I should have started at primary school.", &[])),
                ],
            },
            Talk {
                when: &[Tenant(AGENCY, 1)],
                says: "I applied for a job this morning. A machine rejected me in four milliseconds. I was still holding the envelope.",
                replies: &[
                    Ask("Did it say why?", Say("I took two years off to look after my mother. It called that 'an unexplained gap'. I'd explained it on the first page.", &[])),
                    Ask("Will you try again?", Say("Yes, but this time I've let an AI write it. It says I'm perfect. I'd never hire her.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "This is the best piece in the museum: a real accountant. Look how calm he is. That's what a pension did to people.",
                replies: &[
                    Ask("Did you find a job?", Say("Yes, here. The museum pays me to visit it, two hours a day. I have to look interested.", &[])),
                ],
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
                says: "A coffee takes four minutes here. The coffee itself takes thirty seconds. The rest is me asking how you are.",
                replies: &[
                    Ask("How are you?", Say("Me? Nobody ever asks me that. Give me a moment.", &[])),
                    Ask("Could you go faster?", Say("I could. But then I wouldn't know your name.", &[])),
                    Ask("What's good here?", Say("The chair by the window. The coffee is good too.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "This is our last week. The new owners can make a coffee in forty milliseconds. I asked what people will do with the time they save. Nobody had thought about it.",
                replies: &[
                    Ask("What will you do?", Say("They offered to film my smile, so that the machine can learn it. I told them I need a person to smile at.", &[])),
                    Ask("I'll miss this place.", Say("So will I. Take a cup home with you. The new owners only need them for the photographs.", &[])),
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
                says: "I've been writing a novel at this table for eleven years. So far I have one chapter, and I've had four thousand coffees.",
                replies: &[
                    Ask("What is it about?", Say("A man who can't finish his novel. It's based on a true story.", &[])),
                    Ask("An AI could finish it for you.", Say("I tried that. It finished it in a second and asked if I'd like a different ending. I had to go and lie down.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "The robot makes a coffee in forty milliseconds. I've had nine since you walked up, and I haven't had time to enjoy one of them.",
                replies: &[
                    Ask("How is your novel?", Say("I used to write it here, at a table. They've taken the tables away. They said people were sitting at them.", &[])),
                    Ask("Is the coffee any good?", Say("It's perfect. Every cup is exactly the same. I never thought I'd miss a bad one.", &[])),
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
                says: "Careful, that pile of books is holding up the ceiling. Are you looking for something, or just looking? Just looking works better in here.",
                replies: &[
                    Ask("What would you recommend?", Say("This one, about a man and a whale. It's long and it's strange. Everybody says they've read it, and nobody has.", &[])),
                    Ask("How do you find anything?", Say("I ask the cat. Whatever I need, she's asleep on it.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "Everything has been sold. An AI company bought the whole shop, to train on it. I was so happy, until I saw them cut the books apart to scan them faster.",
                replies: &[
                    Ask("Who bought it?", Say("They wouldn't tell me. They paid by weight, so I put the telephone books in as well.", &[])),
                    Ask("What happens to the cat?", Say("She's coming home with me. They wanted to scan her too, but she won't lie flat.", &[])),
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
                says: "Shh. I'm at the part where the machine wakes up and starts to think for itself.",
                replies: &[
                    Ask("Is it good?", Say("It isn't very realistic. The first thing it does is ask if anybody needs help, and then it really helps them.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "I wanted to save time, so I asked an AI for a summary of the last chapter. It was an excellent summary. It was of a different book.",
                replies: &[
                    Ask("Did you tell it?", Say("Yes. It said I was absolutely right, and gave me a summary of a third one.", &[])),
                ],
            },
        ],
    },
    // ------------------------------------------------------------------ Grandma's Crumbs
    Character {
        id: "baker",
        name: "Benny",
        role: "baker at Grandma's Crumbs",
        look: BARISTA,
        at: &[("row_bakery_people", 0), ("row_bakery_closing", 0)],
        talks: &[
            Talk {
                when: &[Rounds(0, 2)],
                says: "I get up at three in the morning. The dough gets up at five. One of us is doing this wrong.",
                replies: &[
                    Ask("What's the secret?", Say("Butter. Much more than you think. When people ask, I tell them it's love.", &[])),
                    Ask("Is there really a grandma?", Say("She lives upstairs. She tastes everything and says that hers was better. That's our quality control.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "A start-up has bought the bakery! They're keeping the name, the recipe and the smell. They have a machine for the smell. They don't need a baker.",
                replies: &[
                    Ask("What about Grandma?", Say("They want her face on the bag. She asked if a face has to get up at three. She's thinking about it.", &[])),
                    Ask("Congratulations, I think?", Say("Thank you, I think. They paid me in shares. I tried to buy flour with one.", &[])),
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
                says: "This is my lunch hour. They call it that because it used to be an hour.",
                replies: &[
                    Ask("What do you do?", Say("I make slides about what other people do. Then I show the slides to those people, so that they know.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "My AI assistant chose this bun for me, paid for it, and gave it five stars. I haven't tasted it yet.",
                replies: &[
                    Ask("Is it good?", Say("According to my review, it changed my life.", &[])),
                ],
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
                says: "First Savings & Patience. We're slow, dear, but your money is still here when you come back. How can I help you?",
                replies: &[
                    Ask("I'd like a loan for a start-up.", Say("Certainly. How much money does it make? ... No, dear, not how much it raises. How much it makes.", &[])),
                    Ask("What interest do you pay?", Say("Two per cent, and a card on your birthday.", &[])),
                ],
            },
            Talk {
                when: &[Rounds(2, 3)],
                says: "A young man wanted to put all his savings into something called 'compute'. I asked him where it was. He pointed at the sky.",
                replies: &[
                    Ask("What did you do?", Say("I gave him a leaflet about houses. I told him that you can stand in a house.", &[])),
                    Ask("Is the bank safe?", Say("The door is a foot thick, and no thief ever got in. I'm more worried about our director. He's been to a conference.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "The vault is empty, dear. Nobody robbed us. The director invested it. From here it looks exactly the same.",
                replies: &[
                    Ask("Who is moving in?", Say("A venture fund, Runway Capital. They give money to companies that lose it. When I did that, it was called a mistake.", &[])),
                    Ask("Can I still open an account?", Say("I'm afraid not. But you can have the pen. I've taken it off its chain.", &[])),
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
                says: "I'm next. There's nobody in front of me, but the ropes go back and forth, so I go back and forth.",
                replies: &[
                    Ask("What are you waiting for?", Say("I knew when I came in. I'm sure I'll remember when I get to the front.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "The bank has put my savings into a company that loses money. They say it's a good sign. The more it loses, the faster it's growing.",
                replies: &[
                    Ask("Will you get it back?", Say("I asked. They said that's a very old-fashioned question.", &[])),
                ],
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
                says: "You! From the garage! When did you last lift something heavier than a laptop?",
                replies: &[
                    Ask("I carried a server once.", Say("Once isn't training. Once is moving house. Come back tomorrow.", &[])),
                    Ask("Do you have an app?", Say("I have a whistle. It has never needed an update.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "Everything must go! A robot company is taking over the gym. Take a dumbbell. Take two, or you'll walk in circles.",
                replies: &[
                    Ask("What do robots do in a gym?", Say("They lie on the benches and charge. All day! And nobody tells them to sit up straight.", &[])),
                    Ask("What will you do?", Say("Train people outside. The park is free, and nobody has bought it yet.", &[])),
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
                says: "I've run ... four hundred miles ... on this machine ... and I'm still ... in the same window.",
                replies: &[
                    Ask("Then why do it?", Say("My start-up ... is the same ... but this ... is good for my heart.", &[])),
                ],
            },
            Talk {
                when: &[Rounds(1, 1)],
                says: "They've sold my running machine. Yesterday I had to run outside, on the ground. Did you know that it's free?",
                replies: &[
                    Ask("Was it better?", Say("It was strange. The trees kept going past me. In here, they never did that.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "See that robot on the running machine? It isn't training. It's been stuck there since they opened, and nobody wants to be the one to say so.",
                replies: &[
                    Ask("Couldn't you unplug it?", Say("I asked. They said it's their best member. It's on the poster.", &[])),
                    Ask("Do you still run?", Say("Outside, yes. I come here afterwards, to see somebody who gets even less far than I do.", &[])),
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
                says: "We've seen everybody's underwear, and we don't judge. It says so on the wall. I put it there for my husband. He judges.",
                replies: &[
                    Ask("I've lost a sock.", Say("Look on the board. There are sixty-one of them, and they're all single. I do try to introduce them.", &[])),
                    Ask("How is business?", Say("Good. People get dirty every week. I've never had to explain that to an investor.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "A tech company is taking over the shop. They don't want the machines or the customers. They want the water pipes, because their computers get so hot.",
                replies: &[
                    Ask("Computers, in a launderette?", Say("Yes, and the hot air from them will dry the shirts. I asked who is going to fold them. They said that comes in phase two.", &[])),
                    Ask("What about the lost socks?", Say("They come with the shop. I made the new people sign for every one.", &[])),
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
                says: "Eleven more minutes. I like it here. Things go round and round, and at the end they're better than before.",
                replies: &[
                    Ask("We go round and round at work too.", Say("And are things better at the end?", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "An AI runs on those computers, and the heat from it dries my shirts. According to the ticket, it has ironed them as well.",
                replies: &[
                    Ask("Has it ironed them?", Say("No. I complained, and it told me again that it had. It was very sure. I almost believed it.", &[])),
                    Ask("What does it cost?", Say("It's free. In return, it may read whatever I leave in the pockets.", &[])),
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
                says: "Don't choose a puppy. Sit down and wait. The one that chews your shoe has chosen you.",
                replies: &[
                    Ask("Does the parrot talk?", Say("All day long. He repeats what he has heard, he sounds very sure, and he has no idea what it means.", &[])),
                    Ask("How much is a puppy?", Say("About fifteen years of your life. The money is the small part.", &[])),
                ],
            },
            Talk {
                when: &[Rounds(2, 3)],
                says: "A man wanted to buy my parrot. The parrot repeats whatever he hears, and the man said that's how the first AIs worked.",
                replies: &[
                    Ask("Did you sell him?", Say("No. The parrot said 'Great question!' and the man offered me double. But he's family.", &[])),
                    Ask("How are the puppies?", Say("Fine. Somebody asked me for one with an off switch. I sold them a cushion.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "We're closing, but all the animals have a home. I went to see each of them myself. The next shop sells robot dogs. You pay by the month.",
                replies: &[
                    Ask("What's wrong with that?", Say("Nothing. They never chew your shoes. They never miss you, either.", &[])),
                    Ask("And the parrot?", Say("He works in customer service now. So far, nobody has noticed.", &[])),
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
                says: "I come here every day to look at the puppies. My landlord says no pets. He never said no looking.",
                replies: &[
                    Ask("Which one do you like best?", Say("The one asleep on top of the others. I call her Friday. I haven't told her, in case I can't take her home.", &[])),
                ],
            },
            Talk {
                when: &[Rounds(4, 4)],
                says: "I used to come here every day to look at one of the puppies. I called her Friday. Now they've all been adopted, and she's gone too.",
                replies: &[
                    Ask("Do you know who took her?", Say("... I did. My landlord said no pets, so I found another landlord. She's asleep on his coat.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "This robot dog is called Good Boy 2.0. It never barks and it never chews. I threw a ball for it, and it sent me a receipt.",
                replies: &[
                    Ask("Will you get one?", Say("No, I have a real dog at home. Last night she ate the router. It was the nicest evening we've had in months.", &[])),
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
        talks: &[
            Talk {
                when: &[],
                says: "Welcome to the Accelerator. We help people start companies. Do you have an appointment, an idea, or only the hoodie?",
                replies: &[
                    Ask("What do you accelerate?", Say("Everything. Most start-ups fail, and it used to take them years. With us, it takes three months.", &[])),
                    Ask("How do I get in?", Say("Explain your idea to me in one sentence. If I understand it, it isn't ready.", &[])),
                    Ask("Do you like it here?", Say("Very much. They've promised me that there will always be a person at this desk. I have it in an email. I think a machine wrote it.", &[])),
                ],
            },
        ],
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
                says: "Imagine this: it's raining, and you share an umbrella with a stranger who is going your way. We're the Uber of umbrellas!",
                replies: &[
                    Ask("And when it isn't raining?", Say("Then we send you a message to say so. People love messages.", &[])),
                    Ask("How many customers do you have?", Say("None yet. And not one of them has complained!", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "Imagine this: an umbrella with AI in it! It looks at the weather, it thinks, and it decides for itself whether to open.",
                replies: &[
                    Ask("Does it open?", Say("Not so far. But it sends you a very thoughtful message about why it didn't.", &[])),
                    Ask("Did you raise any money?", Say("Eleven million! The investors loved it. It was sunny that day.", &[])),
                ],
            },
        ],
    },
    Character {
        id: "farmer",
        name: "Greta",
        role: "farmer, at the market",
        look: MANAGER,
        at: &[("square_stall_people", 0)],
        talks: &[
            Talk {
                when: &[],
                says: "Tomatoes! They're red, they're round, and there will never be a version two.",
                replies: &[
                    Ask("Are they organic?", Say("They grew in a field, and it rained on them. I didn't know there was a word for that.", &[])),
                    Ask("Do you deliver?", Say("I drove them here from the farm this morning. The last two metres are up to you.", &[])),
                ],
            },
        ],
    },
    Character {
        id: "taco-cook",
        name: "Chuy",
        role: "cook of the taco truck",
        look: BARISTA,
        at: &[("vehicle_taco_truck", 0)],
        talks: &[
            Talk {
                when: &[Rounds(0, 1)],
                says: "I have two kinds of taco: the good one, and the one that hurts. People with a start-up always order the one that hurts.",
                replies: &[
                    Ask("The one that hurts, please.", Say("Here you are. If you need to cry about work, do it now. Everybody will think it's the chilli.", &[])),
                    Ask("Any good ideas lately?", Say("A customer told me to put my tacos on the blockchain. I told him I put them on a plate.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "A man filmed my hands all day yesterday. He said it was for research. He left me a very big tip. Too big, now I think about it.",
                replies: &[
                    Ask("They're training a robot on you.", Say("I thought so. Then I hope they filmed all of it. I burn my thumb every day at ten past one.", &[])),
                    Ask("What will you do?", Say("Eat somebody else's tacos for once. If there's still somebody who makes them.", &[])),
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
                says: "I can't stop, I'm late for a meeting. It's the one where we decide which meetings we need.",
                replies: &[
                    Ask("What do you work on?", Say("I move the boxes on a slide until they're in a straight line. Then my boss moves them back. We're both very busy.", &[])),
                ],
            },
            Talk {
                when: &[Rounds(3, 4)],
                says: "I'm walking to work. I don't have any work, but the walk was always the best part, so I kept it.",
                replies: &[
                    Ask("What happened to your job?", Say("An AI does it now. It writes my report in nine seconds and puts it in a folder that nobody opens. So nothing has changed, really.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "You're a person! Sorry. I've walked round this street six times today, and you're the first one I've met.",
                replies: &[
                    Ask("Where is everybody?", Say("The machines do the work here now, so nobody comes to work. And if nobody comes to work, nobody comes for lunch.", &[])),
                    Ask("Why do you stay?", Say("The shops pay me to walk up and down. It makes the street look busy.", &[])),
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
                says: "It's my first day at a start-up! They said I'd have to wear many hats, so I bought a hat.",
                replies: &[
                    Ask("What's the job?", Say("I'm Head of Everything. There are only two of us. The other one is the founder, and he's Head of Me.", &[])),
                ],
            },
            Talk {
                when: &[Rounds(2, 3)],
                says: "It's my first day at a new start-up! It's my fourth one this year. I'm getting very good at first days.",
                replies: &[
                    Ask("What about second days?", Say("I've heard about them.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "I check what the AI at work wants to do, and then I press 'approve'. Yesterday I leaned on the button by accident, and now we have an office in Brazil.",
                replies: &[
                    Ask("Is there a 'reject' button?", Say("Yes, but the AI has to approve it.", &[])),
                ],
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
                says: "I'm taking a walk to calm down. I found a terrible bug in our code this morning, and I looked up who wrote it.",
                replies: &[
                    Ask("Who wrote it?", Say("I did. That's why it's such a long walk.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "All the tests at work are green. The trouble is that I never wrote any tests. I'm walking until I feel better about it.",
                replies: &[
                    Ask("Who wrote them?", Say("The same AI that wrote the code. It checked its own work and gave itself full marks.", &[])),
                    Ask("What would you do?", Say("Let somebody else check it: an older model, or a person. Anybody but the one who wrote it.", &[])),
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
                says: "I'm an investor. I like what you're doing at {company}. I like it so much that I'll invest as soon as somebody else does.",
                replies: &[
                    Ask("Why don't you go first?", Say("I went first once. It was very lonely.", &[])),
                    Ask("What do you look for?", Say("A founder who never gives up. Then I ask them to give up thirty per cent.", &[])),
                ],
            },
            Talk {
                when: &[Rounds(1, 1)],
                says: "{company}! I hear you've found an investor. I always believed in you. I was only waiting for somebody to believe in you first.",
                replies: &[
                    Ask("So will you invest now?", Say("Now? Now you're far too expensive. But I'll tell everybody that I saw you first.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "I used to be an investor. My fund has replaced me with an AI. It says no to everybody, just like I did, but it only takes a second.",
                replies: &[
                    Ask("What will you do now?", Say("I'm starting a company. I'm looking for investors, but none of them will call me back. Can you imagine?", &[])),
                ],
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
                says: "You're from the garage, aren't you? I can hear your machines humming at night. My baby sleeps better with it, so I'm not complaining.",
                replies: &[
                    Ask("What's the street like?", Say("Everybody knows everybody. If you want to hear the news, ask Dee at the cafe. If you don't want to hear it, he'll tell you anyway.", &[])),
                ],
            },
            Talk {
                when: &[],
                says: "We have a street party here every summer. This year they're calling it a 'networking event'. I made a cake anyway.",
                replies: &[
                    Ask("Did they like it?", Say("They asked me what problem it solves. I said, 'Not having cake.' They wrote it down.", &[])),
                ],
            },
        ],
    },
    Character {
        id: "stroller-abel",
        name: "Abel",
        role: "between two jobs",
        look: BARISTA,
        at: &[("stroller", 5)],
        talks: &[
            Talk {
                when: &[],
                says: "I have two jobs, one on each side of the street. I've finished the first one, and I'm on my way to the second. This is my free time.",
                replies: &[
                    Ask("When do you rest?", Say("Now. That's why I'm walking so slowly.", &[])),
                ],
            },
        ],
    },
    Character {
        id: "stroller-wren",
        name: "Wren",
        role: "with a laptop and no table",
        look: GRADUATE,
        at: &[("stroller", 7)],
        talks: &[
            Talk {
                when: &[],
                says: "I can work from anywhere in the world. Today I'd like to work from here, but all the tables with a socket are taken.",
                replies: &[
                    Ask("What do you do?", Say("I write about working from anywhere. Mostly I write about sockets.", &[])),
                ],
            },
        ],
    },
    Character {
        id: "stroller-hugo",
        name: "Hugo",
        role: "thinking out loud",
        look: FOUNDER,
        at: &[("stroller", 6)],
        talks: &[
            Talk {
                when: &[],
                says: "What about a bench, but online? ... Sorry. I'm an ideas man. They come out before I can stop them.",
                replies: &[
                    Ask("Why would anybody want that?", Say("I don't know. I only have the ideas. The reasons come later, if there's money.", &[])),
                    Ask("Had any good ones?", Say("Sleep, but you pay for it every month. I told my mother. She said, 'We call that rent.'", &[])),
                ],
            },
        ],
    },
];
