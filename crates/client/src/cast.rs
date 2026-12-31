//! Everybody one can talk to, and every word they say.
//!
//! To give somebody lines, add a `Character` here or a `Talk` to one that is there:
//! - `at` says who they are on the street: a model of the library and which of the people on its card
//!   (`("row_cafe_people", 0)`), somebody of `row::POSTED` by name, or a stroller by number. One
//!   character can have several places, one after the other, as the shops change.
//! - `look` is a model of their own: a line in `LOOKS` of `crates/game3d/models/rocketbox.py` makes one.
//! - `talks` are tried from the top, and the first whose conditions all hold is the one they have.
//! - What the player can answer is a tree: `Say` goes on with its own replies, or, with none, comes back to those of
//!   the start that are left (for things one asks). `End` closes the subject: they have said their last word. `bye`
//!   is how the player leaves, and `again` how they are greeted after a talk that came to its end (`""`: it is had again).
//!
//! How they talk (Ivan, 2026-12-29: most lines still made little sense. They were jokes with a name over them: a
//! stranger opened with a punchline, the player asked what the next one needed, and nobody listened to anybody):
//! - It is a conversation between two people. Read it aloud, both sides, along every branch, before anything else.
//! - They open with what they are busy with, or with what they want from the player: a question, a favour, an
//!   apology. Never with a line that is finished by itself.
//! - The player is somebody: the founder of an AI company, whose last one failed. The replies are what such a person
//!   would say, and differ in what they give away or how they take it. They are not cues for a joke.
//! - What comes next is an answer to exactly that reply, and would not fit after the other one. They may ask back.
//!   Nobody ends on a question that the player can't answer.
//! - Funny is what happens to them, not how well they put it. Most of them don't know that it is funny. One
//!   joke in a talk is enough, and a talk can do without.
//! - Everybody has their own way of talking, their own worry, and one thing they want. Plain, short, spoken words.
//! - Everybody can be met for the first time in any round, so a talk leans on nothing from an earlier round, and an
//!   answer on nothing that was said in another branch.
//! - It is true: of what the player sees there in that round, of who they look like, and of what the game does.
//! - A job is offered in the first conversation. Whoever has one to agree on (`Do`) right now gets an exclamation
//!   mark over their head (`talk::mark`).
//!
//! The tests see to it that everybody on the street is somebody, has something to say in every round they are
//! there, and that it fits in the window.

use autonation_sim::jobs::JobStage::{Done, Offered, Ready, Underway};
use crate::people::{BARISTA, HIRE, street};
use autonation_sim::config::Level;
use crate::talk::Deed::{HandOver, Hire, Meet, Pitch as Pitches, TakeJob, TakeOrder};
use crate::talk::If::{First, Introduces, Job, Order, Pitch, Recruits, Rounds, Step, Tenant};
use crate::talk::Talk;
use crate::talk::Then::{Do, End, Say};
use crate::talk::Reply as Ask;

pub struct Character {
    /// never shown; kept in saves, so it stays the same
    pub id: &'static str,
    pub name: &'static str,
    /// what they are, after their name: "owner of Hire & Sons"
    pub role: &'static str,
    /// their model: nobody else on the street has it
    pub look: &'static str,
    pub at: &'static [(&'static str, usize)],
    pub talks: &'static [Talk],
}

/// Who has this place.
pub fn at(spot: (&str, usize)) -> &'static Character {
    CAST.iter().find(|c| c.at.contains(&spot)).unwrap_or_else(|| panic!("nobody is cast as {spot:?}"))
}

const AGENCY: &str = "agency";

pub static CAST: &[Character] = &[
    // ------------------------------------------------------------------ Hire & Sons, whose job this is
    Character {
        id: "mr-hire",
        name: "Mr Hire",
        role: "owner of Hire & Sons",
        look: HIRE,
        at: &[("mr-hire", 0)],
        talks: &[
            Talk {
                when: &[Recruits],
                says: "Good morning. Hire & Sons, we find people jobs. This is {who}, who left school in June and has been in here every morning since. Are you the one who's looking for somebody?",
                replies: &[
                    Ask("What can {who} do?", Say("Whatever the room is for. A junior takes longer than somebody with experience, but the work is just as good. I wouldn't send you anybody I hadn't talked to myself.", &[])),
                    Ask("What does it cost me?", Say("{price}. You pay me once, and they stay for as long as you want them. Nobody has ever asked me about a salary. I've stopped bringing it up.", &[])),
                    Ask("Welcome to {company}, {who}.", Do(Hire, "That's settled, then. {who} is coming over with you. And here's my card: when you need another junior, call me from the room they're for, and I'll send one straight over.")),
                ],
                bye: "I'll think about it, Mr Hire.",
                again: "",
            },
            Talk {
                when: &[Introduces(Level::Intermediate)],
                says: "Good, it's you. I've got people on my books now who've done this work for a few years. I don't send those to somebody I haven't talked to. Have you got a minute?",
                replies: &[
                    Ask("What's the difference?", Say("They've done it all before, somewhere else. So they get through a good deal more in a day than a junior does. The work itself is the same.", &[])),
                    Ask("What do they cost?", Say("{price} each, and you only pay it once. If it were my money, I'd start with the room that all the others are waiting for.", &[])),
                    Ask("I'd be glad to have one.", Do(Meet(Level::Intermediate), "Then I'll tell them that you're all right. You know how it works: call me from the room, say that you want an intermediate, and they'll be there.")),
                ],
                bye: "I'll come back for that, Mr Hire.",
                again: "",
            },
            Talk {
                when: &[Introduces(Level::Senior)],
                says: "I had a call about you this morning. There are a few seniors who'd like to work for {company}. They've been at this for fifteen years, so they want to know what sort of place it is before they say yes.",
                replies: &[
                    Ask("What did you tell them?", Say("That it's a young company across the avenue, and that it has to do with AI. One of them asked how long you'd need a senior for, then. I told him to ask you that himself.", &[])),
                    Ask("What does a senior cost?", Say("{price}, once. I know, it's a lot. The trouble with experienced people is that they know what they're worth.", &[])),
                    Ask("Tell them it's a good place.", Do(Meet(Level::Senior), "I'll do that. I hope it's true, because they'll ring me if it isn't. Call me from the room when you want one.")),
                ],
                bye: "Let me think about it, Mr Hire.",
                again: "",
            },
            Talk {
                when: &[Introduces(Level::Staff)],
                says: "You've come at the right time. Once in a while I hear from somebody who can do the work of a whole room. They call themselves staff engineers. They don't look for jobs, but they've asked me about yours.",
                replies: &[
                    Ask("What do they want to know?", Say("If anybody will disturb them. That's all they ask. They've been to a great many meetings, and I don't think they enjoyed them.", &[])),
                    Ask("What does one cost?", Say("{price}. Once, but still. I had to ask them to say it again, and then I sat down.", &[])),
                    Ask("They'll have their peace here.", Do(Meet(Level::Staff), "That's what they were hoping for. Call me from the room, as usual. And if the door's shut when you come by, don't knock.")),
                ],
                bye: "I'll come back for that, Mr Hire.",
                again: "",
            },
            Talk {
                when: &[Order("hire-and-sons")],
                says: "Have you got a moment? My sons say that we need software, like everybody else. I don't know much about it. But I do know that I don't like to be kept waiting.",
                replies: &[
                    Ask("What would you need from us?", Say("I want to see you {order}. My eldest wrote that down for me. He says that whoever can do that will still be here next year.", &[])),
                    Ask("What would you pay?", Say("{pays}, from the day you've done it, and for good. There's no hurry. We've been here for ninety-five years.", &[])),
                    Ask("You'll have it, Mr Hire.", Do(TakeOrder("hire-and-sons"), "Good. I'll tell the boys. They've been clearing a shelf for it since this morning. I haven't told them that you can't put it on a shelf.")),
                ],
                bye: "Let me think about it, Mr Hire.",
                again: "",
            },
            Talk {
                when: &[Job(AGENCY, Offered)],
                says: "You're from {company}? Good, I was about to come over. I'm Hire, and this is my agency. We've had four hundred applications since Monday, and my sons and I can't read them all. Could you build something that does?",
                replies: &[
                    Ask("What do you need, exactly?", Say("There's a room at the back that we don't use. Applications come in on one side. I want each of them put together with a job, and sent out on the other side. To start with, {asks}.", &[])),
                    Ask("What does it pay?", Say("I'll buy the machines, so it costs you nothing. Once it works, I pay you for every minute it runs. And I'll show your reviewers how we check people. We've been doing that for ninety-five years.", &[])),
                    Ask("All right, I'll do it.", Do(TakeJob(AGENCY), "Thank you. The room is behind the desks, and I've unlocked the door for you. Take the time you need. That pile isn't going anywhere.")),
                ],
                bye: "See you later, Mr Hire.",
                again: "",
            },
            Talk {
                when: &[Job(AGENCY, Underway), Step(AGENCY, 0)],
                says: "There you are. Is it coming along? For now all I want is {asks}. Don't worry about who they are yet. Just get that pile moving.",
                replies: &[
                    Ask("How does it work again?", Say("The applications come in at the in tray, and the job cards come off the wall. A matching desk takes one of each and puts them together. That goes in the out tray, and somebody has a job.", &[])),
                    Ask("How am I doing?", Say("The meter on the wall says: \"{does}.\" My eldest used to do that part by hand. He goes in to look at it every hour.", &[])),
                ],
                bye: "See you later, Mr Hire.",
                again: "",
            },
            Talk {
                when: &[Job(AGENCY, Underway), Step(AGENCY, 1)],
                says: "The speed is fine, thank you. But I've had the shipyard on the phone. We sent them a welder on Monday and nobody turned up. I rang the number on his application, and it doesn't exist. I don't think he does either.",
                replies: &[
                    Ask("Somebody made him up?", Say("Some program did. They send out applications by the hundred, and nobody looks whether there's a person behind them. On paper I can't tell them apart. So what I need now is {asks}.", &[])),
                    Ask("How do I catch them?", Say("Put a screening bot in front of the matching desk. It reads them all and picks out the ones it doesn't trust. Those go in the shredder.", &[
                        Ask("And if it trusts all of them?", Say("Then look at which model it runs. If it's the one that wrote them, of course it likes them. Give it an older one.", &[])),
                    ])),
                    Ask("How am I doing?", Say("The meter on the wall says: \"{does}.\" I used to know everybody we placed by name. Now I'm glad when they have one.", &[])),
                ],
                bye: "See you later, Mr Hire.",
                again: "",
            },
            Talk {
                when: &[Job(AGENCY, Underway), Step(AGENCY, 2)],
                says: "The shipyard is happy again. But I went through the shredder last night, and some of those people were real. One woman had taken a year off to look after her mother. That's all that was wrong with her.",
                replies: &[
                    Ask("Why did the bot throw her out?", Say("It doesn't trust anything out of the ordinary, and half of the people it throws out are just that. I want them back. With them, we should manage {asks}.", &[])),
                    Ask("How do I tell who's real?", Say("You ring their last boss. That's how we've always done it. There's a reference phone you can put in. It takes its time, so only give it the ones that the bot isn't sure about.", &[
                        Ask("And after the call?", Say("If their boss remembers them, send them back to the matching desk. If nobody there has ever heard of them, shred them.", &[])),
                    ])),
                    Ask("How am I doing?", Say("The meter on the wall says: \"{does}.\" My youngest made all those calls until now. This morning he asked me what he should do today.", &[])),
                ],
                bye: "See you later, Mr Hire.",
                again: "",
            },
            Talk {
                when: &[Job(AGENCY, Ready)],
                says: "I stood next to the out tray this morning with my coffee, and it didn't need me once. It does everything I asked for. So I suppose we sign, and from then on it runs without us.",
                replies: &[
                    Ask("Let's sign.", Do(HandOver(AGENCY), "There you are, signed. They want to turn the shop into a museum about jobs. They asked if I'd stay on and stand at the door. I said yes before they'd finished asking.")),
                    Ask("Are you sure about this?", Say("No. But last year half of the people who wrote to us never got an answer, and now they all do. It's better at this than we were. Go on, before I change my mind.", &[])),
                    Ask("I'd like to improve it first.", End("Of course. Come and find me when you're done. I'll be here.")),
                ],
                bye: "See you later, Mr Hire.",
                again: "",
            },
            Talk {
                when: &[Job(AGENCY, Done)],
                says: "Good morning, and welcome to the Museum of Jobs. Tickets are ... Oh, it's you. Sorry. I say that to everybody now.",
                replies: &[
                    Ask("How is the line doing?", Say("The meter on the wall says: \"{does}.\" I still go in and look at it. It's a strange feeling, to see it all work and have nothing to do.", &[])),
                    Ask("Could it be better?", Say("You could always do the same with less money, or in less space. They tell me there's a medal for that, and then it pays you more, too.", &[])),
                    Ask("How are your sons?", Say("The eldest sells the tickets, and the youngest went back to school. The middle one sent an application to our own line. It found him a job in two days. I didn't know whether to laugh.", &[])),
                ],
                bye: "See you later, Mr Hire.",
                again: "",
            },
            Talk {
                when: &[Rounds(0, 1), First],
                says: "Good morning. Hire & Sons, we find people jobs. Are you looking for one, or are you looking for somebody?",
                replies: &[
                    Ask("I'm looking for somebody.", Say("Then you've come to the right place. Whoever I send you will want a room to work in, so have one ready for them. After that it's quick.", &[
                        Ask("What does that cost me?", End("You pay me once, and they stay for as long as you want them. Juniors don't cost much. If you want somebody faster, I charge more.")),
                        Ask("Are they any good?", End("They all do good work. The juniors just need longer. I wouldn't send you anybody I hadn't talked to myself.")),
                    ])),
                    Ask("I've just started {company}.", Say("{company} ... Is that the garage across the avenue? What is it that you do there?", &[
                        Ask("Artificial intelligence.", Say("Ah. My sons talk about that. Is it true that it puts people out of work, or is that only in the papers?", &[
                            Ask("It helps them work.", End("Good. Then you'll need people, and I've got people. Come and see me when you do.")),
                            Ask("I don't know yet.", End("Well, that's honest. Most people who come in here tell me they know exactly what they're doing.")),
                        ])),
                        Ask("I'm still working that out.", End("Then hire somebody and work it out together. That's how my grandfather started this place.")),
                    ])),
                    Ask("Neither. I'm just looking around.", End("Go ahead. The cafe across the street is good, tell Dee I sent you. And if you ever need staff, you know where I am.")),
                ],
                bye: "Have a good day, Mr Hire.",
                again: "",
            },
            Talk {
                when: &[Rounds(0, 1)],
                says: "Hello again. How are things over at the garage?",
                replies: &[
                    Ask("We have more work than we can do.", Say("Then take somebody on. I've got people who could start this afternoon. Or is that what the AI is for?", &[
                        Ask("For now, people do the work.", End("For now. My father was told the same about the typewriter. We found something for all of those typists in the end, but it took years.")),
                        Ask("That's the idea, yes.", End("Hm. Well, then somebody will have to find new jobs for the people you don't need. I won't run out of work.")),
                    ])),
                    Ask("Slowly. How is business here?", End("Steady. There's always somebody who needs work and somebody who needs a hand. My sons want to put it all on a computer. I've asked them to wait until I retire.")),
                ],
                bye: "See you later, Mr Hire.",
                again: "",
            },
            Talk {
                when: &[],
                says: "You know about computers, don't you? I've had two hundred applications this week for a single job, and every letter is perfect. There isn't one spelling mistake in the whole pile.",
                replies: &[
                    Ask("Maybe they're just good.", Say("All two hundred? I rang six of them this morning. None of the numbers exist.", &[
                        Ask("Then there's nobody behind them.", End("That's what I'm afraid of. And somewhere in that pile are the people who wrote their own letter, and I can't find them.")),
                    ])),
                    Ask("They get an AI to write them.", Say("I can't really blame them. But if they all sound the same, how do I know who to ring?", &[
                        Ask("Get a machine to read them.", End("A machine to read what a machine wrote, and I pay for it. Well, let me think about it. I can't go on like this.")),
                        Ask("Talk to them in person.", End("That's how I've always done it, a quarter of an hour each. With two hundred people, that's more than a week.")),
                    ])),
                ],
                bye: "See you later, Mr Hire.",
                again: "Another sixty have come in since we spoke. All perfect.",
            },
        ],
    },
    Character {
        id: "hire-son",
        name: "Hire Junior",
        role: "one of the sons",
        look: street("models/person_photo_son.gltf"),
        at: &[("row_agency_people", 1), ("row_agency_closing", 1)],
        talks: &[
            Talk {
                when: &[Tenant(AGENCY, 0)],
                says: "Hello! Have you come about a job? Sit down if you can find a chair. I'll just move these.",
                replies: &[
                    Ask("I run {company}, actually.", Say("Oh, you're the ones with the AI! Please don't tell my father I asked, but ... could it read applications?", &[
                        Ask("Yes, I think it could.", End("Right. It's just that reading applications is what I do. It's all I do. I'm not sure why I asked.")),
                        Ask("Not very well yet.", End("Okay. Good! I mean, not good for you. Good for me.")),
                    ])),
                    Ask("What do you do here?", Say("I read the applications and put them away. One of my brothers finds the matching job, and the other one rings their old boss. One day the three of us are supposed to be our father.", &[])),
                ],
                bye: "I'll let you work.",
                again: "Sorry, I'm in the middle of the letter M. My father's at the front door, if you need him.",
            },
            Talk {
                when: &[],
                says: "Mind the boxes. My father says that the machines at the back are going to read the applications from now on, so I'm clearing my desk.",
                replies: &[
                    Ask("I'm sorry about that.", Say("It's all right. I read eleven an hour, I timed it once. How many does yours do?", &[
                        Ask("About eight hundred.", End("Eight hundred. Okay. No, that's fair. I'd have picked the machine too.")),
                        Ask("It isn't a competition.", End("It is a bit, though. But thank you.")),
                    ])),
                    Ask("What will you do now?", Say("I don't know. I started here straight after school, so I've never applied for anything. I've read thousands of those letters, and I've no idea how to write one.", &[
                        Ask("You know what not to write.", End("That's true. I'd never write that I'm passionate about logistics. Nobody we hired ever was.")),
                        Ask("Just write what you're like.", End("That's what my father always tells people. I'll try it. It's harder than it sounds.")),
                    ])),
                ],
                bye: "Good luck.",
                again: "Still packing. I had no idea I owned this many pens.",
            },
        ],
    },
    Character {
        id: "jobseeker",
        name: "Nadia",
        role: "looking for a job",
        look: street("models/person_photo_jobseeker.gltf"),
        at: &[("row_agency_people", 0), ("row_agency_closing", 0), ("row_agency_ai", 0)],
        talks: &[
            Talk {
                when: &[Tenant(AGENCY, 0)],
                says: "Excuse me, do you work here? This card says they want a junior, and then it says ten years of experience. Is that a mistake?",
                replies: &[
                    Ask("I don't work here, sorry.", Say("Oh. You looked as if you knew what you were doing. Are you looking for something too?", &[
                        Ask("No, I'm hiring, for {company}.", End("Really? Then do me a favour. When you want a junior, just write 'junior'.")),
                        Ask("No, I'm just passing.", End("Lucky you. I've been here since nine.")),
                    ])),
                    Ask("I think that card is mine.", Say("Oh no, I'm sorry. Well, no, I'm not. Do you really need ten years?", &[
                        Ask("Honestly? No.", End("Then take it off the card! I'd have applied. I bet there are fifty people who read that and went home.")),
                        Ask("I copied it from another card.", End("I think everybody did. I've seen that same sentence four times today.")),
                    ])),
                ],
                bye: "Good luck with the search.",
                again: "Nothing yet. There's a card for a lighthouse keeper, and I'm starting to think about it.",
            },
            Talk {
                when: &[Tenant(AGENCY, 1)],
                says: "Can I show you something? I sent off an application this morning, and they've already said no. It took them four seconds.",
                replies: &[
                    Ask("Did they say why?", Say("There are two years missing in my CV. I was looking after my mother. I explained it in the letter, but I don't think anybody read the letter.", &[
                        Ask("Somebody should have.", End("Yes. I don't even mind the no so much. I'd just have liked a person to say it.")),
                        Ask("That may have been our machine.", End("Yours? Then tell it something from me. Those two years aren't missing. I was busy.")),
                    ])),
                    Ask("Will you try again?", Say("I already have. This time I let an AI write it. It left out my mother and made me a team leader. I'll probably get an interview.", &[])),
                ],
                bye: "I hope it works out.",
                again: "Still nothing. I keep looking at my phone as if it could help.",
            },
            Talk {
                when: &[],
                says: "Look, he's even got the stapler. My father was an accountant. He used to sit exactly like that.",
                replies: &[
                    Ask("Do you come here often?", Say("I work here. They pay me to walk around, so that it doesn't look empty. Two hours in the morning and two in the afternoon.", &[
                        Ask("Is it a good job?", End("It's a job. I'd been looking for one for so long that I didn't ask many questions. My mother tells people I'm in education.")),
                        Ask("What did you do before?", End("I planned the routes for a bus company. I was good at it. Something else plans them now, and the buses are still on time. That's the annoying part.")),
                    ])),
                    Ask("What would he say about this?", Say("He'd find it funny. He always said that nobody ever looked at him while he was working.", &[])),
                ],
                bye: "Enjoy the museum.",
                again: "I'm on my break. I'm spending it in the museum, apparently.",
            },
        ],
    },
    // ------------------------------------------------------------------ The Daily Grind, then Lattency
    Character {
        id: "cafe-owner",
        name: "Dee",
        role: "owner of The Daily Grind",
        look: BARISTA,
        at: &[("row_cafe_people", 0), ("row_cafe_closing", 0), ("cafe-owner", 0)],
        talks: &[
            Talk {
                when: &[Order("daily-grind")],
                says: "There you are! I've been meaning to catch you. Everybody tells me that I need AI. The milkman told me. Can I just order some, or is there a form?",
                replies: &[
                    Ask("How much of it do you want?", Say("Enough for people to stop asking me. So if you {order}, that ought to do it. I'll find somewhere to put them.", &[])),
                    Ask("What would you like to pay?", Say("{pays}, once it's all there? You can say if that's silly. With coffee I always know what things cost.", &[])),
                    Ask("No form. We'll get to work.", Do(TakeOrder("daily-grind"), "Oh, that was easy! Thank you. I'll tell the milkman. He's got shares in something, so he'll be pleased.")),
                ],
                bye: "Let me think about it, Dee.",
                again: "",
            },
            Talk {
                when: &[Rounds(0, 0)],
                says: "Morning! What can I get you? It takes about four minutes, so have a seat if you like.",
                replies: &[
                    Ask("Just a coffee, please.", Say("Coming up. You're new, aren't you? I know everybody who walks past here, and I don't know you.", &[
                        Ask("I've moved into the garage.", Say("So that's you! There's been a light on in there at three in the morning. What are you up to, if I can ask?", &[
                            Ask("We're building things with AI.", End("At three in the morning? Then you're going to need a lot of coffee. This one's on the house.")),
                            Ask("Starting again. It's my last try.", End("I'm the fifth cafe in this shop, you know. The other four closed. I've been here nine years now. Your coffee's on me.")),
                        ])),
                        Ask("I'm just passing through.", End("That's what I said nine years ago. Here you go. Careful, it's hot.")),
                    ])),
                    Ask("Four minutes for a coffee?", Say("The coffee takes thirty seconds. The rest is people telling me about their children. I could be quicker, but then I'd never find out how the exams went.", &[])),
                ],
                bye: "Thanks, Dee. See you.",
                again: "There you are! Give me four minutes.",
            },
            Talk {
                when: &[Rounds(1, 1)],
                says: "Hey, it's {company}! I've placed an order with you. Everybody says a cafe needs AI now. To be honest, I'm not sure what for.",
                replies: &[
                    Ask("What would you like it to do?", Say("I thought the coffee machine could suggest something. You know, 'how about a bun with that?' But I already do that myself.", &[
                        Ask("Then why do you want it?", End("Because my sister's cafe hasn't got it, and the one next to hers has, and guess where the queue is. I can't be the one without.")),
                        Ask("We'll think of something.", End("Good. Just don't let it chat with people too much. That part is mine.")),
                    ])),
                    Ask("You'd be fine without it.", Say("You're not much of a salesman, are you? But there were people in here last week, measuring the walls. They didn't order anything. When they come back, I'd like to look modern.", &[])),
                ],
                bye: "See you, Dee.",
                again: "I'm still not sure about this AI. But sit down, have something.",
            },
            Talk {
                when: &[Rounds(3, 9)],
                says: "I only live round the corner, so I still come by in the mornings. I bring my own coffee now. How are you getting on with my order?",
                replies: &[
                    Ask("We're working on it.", End("No rush. I've got all day. I'd forgotten that days are this long, when nobody wants anything from you.")),
                    Ask("How's the coffee in there?", Say("It's good, and that's what annoys me. But nobody in that queue says a word to anybody. I stood there for twenty minutes yesterday, and I still don't know a single name.", &[])),
                ],
                bye: "See you, Dee.",
                again: "Morning! I'm not queueing, I'm only looking.",
            },
            Talk {
                when: &[],
                says: "It's only filter coffee today, I'm afraid. The big machine is packed already. We're closing on Friday. Somebody made me an offer, and I took it.",
                replies: &[
                    Ask("What happened?", Say("They have a robot arm that makes a coffee before you've finished ordering it. I could have fought that for another year. I'd rather stop while people are still sad about it.", &[])),
                    Ask("What will you do now?", Say("Sleep until eight, for a start. They wanted to film me smiling, so that the machine can learn it. I said no. Well, first I asked how much, and then I said no.", &[])),
                    Ask("I'll miss this place.", End("Me too. Here, take a cup with you, a proper one. The new people only use paper.")),
                ],
                bye: "Take care, Dee.",
                again: "You again! Go on, one more. I have to use up the beans.",
            },
        ],
    },
    Character {
        id: "cafe-regular",
        name: "Oskar",
        role: "a regular",
        look: street("models/person_photo_novelist.gltf"),
        at: &[("row_cafe_people", 1), ("row_cafe_ai", 0)],
        talks: &[
            Talk {
                when: &[Rounds(0, 1)],
                says: "Did you want this table? I can move my papers. I've been here since eight, and all I have is one sentence.",
                replies: &[
                    Ask("No, stay. What are you writing?", Say("A novel. I've been at it for eleven years. A man comes home after a long time, and he stands in front of his own door. I can't decide if he should knock.", &[
                        Ask("He should knock.", End("You think so? Then I'd have to write what they say to him. I've been putting that off for years. But you're right. He should knock.")),
                        Ask("Eleven years is a long time.", End("Dee thinks so too. Then I get another coffee, and we talk about something else.")),
                    ])),
                    Ask("An AI could help you with that.", Say("I tried one. It wrote me an ending while I was hanging up my coat. And it was fine, that's the worst part. I haven't opened that file since.", &[
                        Ask("So use it.", End("I could. But I've been looking forward to that ending for eleven years. I'd like to be there when it happens.")),
                        Ask("Fine isn't the same as good.", End("No. No, it isn't. Thank you. I'm going to write that down, if you don't mind.")),
                    ])),
                ],
                bye: "I'll let you write.",
                again: "Two sentences now. It's going well today.",
            },
            Talk {
                when: &[],
                says: "Do you know how to make it stop? I asked for one coffee, and it's made me three. I haven't finished the first.",
                replies: &[
                    Ask("Just walk away.", End("I tried. It keeps calling for somebody named Brain until I come back. I think that's me.")),
                    Ask("Weren't there tables here?", Say("Yes, inside. Mine was the one by the window. Dee let me sit there all day for the price of one coffee. These people want you gone before you've got the lid on.", &[
                        Ask("Where do you write now?", End("At home. It's very quiet there. I've finished two chapters, so I suppose I should be grateful.")),
                        Ask("Have you told them?", End("There's nobody to tell. There's a screen, and it asked me to rate my visit.")),
                    ])),
                    Ask("Is it good coffee?", Say("Very good. If I'm honest, it's better than Dee's was. I'd still rather have Dee's.", &[])),
                ],
                bye: "Good luck with the coffee.",
                again: "It's up to five now. Please, take one.",
            },
        ],
    },
    // ------------------------------------------------------------------ Dog-Eared Books
    Character {
        id: "bookseller",
        name: "Iris",
        role: "keeper of Dog-Eared Books",
        look: street("models/person_photo_bookseller.gltf"),
        at: &[("row_books_people", 0), ("row_books_closing", 0), ("bookseller", 0)],
        talks: &[
            Talk {
                when: &[Order("dog-eared-books")],
                says: "Oh, good, it's you. I'm starting again! I've got forty books at home and a cart on order. But this time I only want to do the books. Could somebody else do the bills, and the post, and all of that?",
                replies: &[
                    Ask("Somebody, or something?", Say("Something is fine. My nephew has worked it out. He says that if you {order}, there's nothing left for me to do but read.", &[])),
                    Ask("What can you pay?", Say("{pays}, once it's running. Those people paid me well for the old shop. I'd like some of it to go to somebody who asked me first.", &[])),
                    Ask("You do the books. We do the rest.", Do(TakeOrder("dog-eared-books"), "That's just what I wanted to hear. Come by when the cart is here, and pick one. Not the atlas, though. The cat's on it.")),
                ],
                bye: "Let me think about it, Iris.",
                again: "",
            },
            Talk {
                when: &[Rounds(0, 0)],
                says: "Hello! Mind that pile, it's not very steady. Are you looking for anything in particular?",
                replies: &[
                    Ask("Something about starting over.", Say("Did something go wrong, or are you just curious?", &[
                        Ask("My last company went under.", End("Then stay away from the business shelf. Those are all by people it went well for. Take this one: a man loses his ship and all his men, and still gets home. Pay me when you've read it.")),
                        Ask("Just curious.", End("Then look on the cart outside. Any book is two dollars, and the ones with a sad ending are one. I sell more of the sad ones.")),
                    ])),
                    Ask("How do you find anything here?", Say("I remember where I put it. My nephew wants to make me a list on the computer. I told him I'd only lose the list.", &[])),
                    Ask("I'm just looking, thanks.", End("Take as long as you like. If the cat's asleep on the one you want, just lift her off. She won't mind.")),
                ],
                bye: "Thanks, Iris.",
                again: "Go and have a look round. I got some new ones in. Well, new to us.",
            },
            Talk {
                when: &[Rounds(2, 9)],
                says: "I'm waiting for my cart. They said between nine and five. I've brought a book, so I don't mind, but the cat's at home alone with the other thirty-nine.",
                replies: &[
                    Ask("We're working on your order.", End("Thank you. I haven't opened a single bill since I asked you. It's been wonderful.")),
                    Ask("Why a cart, and not a shop?", Say("You can push a cart away. If anybody comes and wants to buy all of it at once again, I'll just walk a bit faster.", &[])),
                ],
                bye: "See you soon, Iris.",
                again: "No cart yet. But I've got to the good part of the book.",
            },
            Talk {
                when: &[],
                says: "I'm sorry, there's nothing left to buy. Somebody took the whole shop on Tuesday, every single book. I thought it was for a library.",
                replies: &[
                    Ask("What was it for?", Say("They're teaching a computer to write. I was quite proud, until I saw how they do it. They cut the backs off, so that the pages go through the scanner faster.", &[
                        Ask("All of them?", End("All but one. I had it under my coat when they counted. Please don't tell anybody.")),
                        Ask("I run an AI company myself.", Say("Oh. It wasn't you, it was somebody else. But would you have done it any differently?", &[
                            Ask("I hope so.", End("So do I. They told me that they loved books, too.")),
                            Ask("Probably not.", End("Well, thank you for saying so. They told me that they loved books.")),
                        ])),
                    ])),
                    Ask("What happens to the cat?", Say("She's coming home with me. She's furious. She's slept on the same atlas for six years, and now it's in a box.", &[])),
                ],
                bye: "Take care, Iris.",
                again: "It looks so much bigger without the books. I don't like it.",
            },
        ],
    },
    Character {
        id: "reader",
        name: "Tom",
        role: "who has read half the shop",
        look: street("models/person_photo_reader.gltf"),
        at: &[("row_books_people", 1), ("row_books_closing", 1)],
        talks: &[
            Talk {
                when: &[Rounds(0, 0)],
                says: "Sorry, did you want the chair? I won't be long. I've only got a hundred pages left.",
                replies: &[
                    Ask("No, stay. What are you reading?", Say("It's an old one. A machine wakes up and takes over the world. It's good, but it takes them ten chapters to explain how it escaped. Wouldn't somebody just let it out?", &[
                        Ask("Why would anybody do that?", End("Because it offered to answer their emails. I'd have let it out by page three.")),
                        Ask("I found one on an old laptop.", End("Ha! That's a terrible beginning. Nobody would believe it.")),
                    ])),
                    Ask("Don't you ever buy one?", Say("One a year, at Christmas. The rest I read in this chair. Iris pretends she hasn't noticed.", &[])),
                ],
                bye: "Enjoy the book.",
                again: "Ninety pages. Please don't tell me how it ends.",
            },
            Talk {
                when: &[],
                says: "They're letting me finish this one before they take the chair. Do you know it? I'd ask Iris, but she's too upset to talk about books.",
                replies: &[
                    Ask("What is it about?", Say("There's a machine that takes over everything, bit by bit, and nobody minds, because it's so helpful. When I started it, I thought that was a bit far-fetched.", &[])),
                    Ask("You could ask an AI about it.", Say("I did. It told me how it ends, and that was wrong. I said so, and it apologised and told me another ending. That was wrong too. It was very nice about it.", &[
                        Ask("They do that.", End("I noticed. I'd rather somebody said, 'I haven't read it.' Then I could tell them about it.")),
                        Ask("I haven't read it either.", End("Really? Oh, then sit down, I'll tell you. No, wait. Read it first. I'll leave it here for you when I'm done.")),
                    ])),
                ],
                bye: "I'll let you finish.",
                again: "Twelve pages. I'm reading as slowly as I can.",
            },
        ],
    },
    // ------------------------------------------------------------------ Grandma's Crumbs
    Character {
        id: "baker",
        name: "Bonnie",
        role: "baker at Grandma's Crumbs",
        look: street("models/person_photo_baker.gltf"),
        at: &[("row_bakery_people", 0), ("row_bakery_closing", 0), ("baker", 0)],
        talks: &[
            Talk {
                when: &[Order("grandmas-crumbs")],
                says: "Good morning, love! I'm to ask you something from Grandma. She's heard that the bank has an app. Now she says that if the bank can have one, so can she.",
                replies: &[
                    Ask("What sort of app does she want?", Say("She doesn't mind, as long as it's fresh. She wants you to {order}. She won't touch anything that's been lying about.", &[])),
                    Ask("What does she want to pay?", Say("{pays}, when it's done. She keeps her money in a biscuit tin. It turns out that it's a very big tin.", &[])),
                    Ask("Tell her they'll be warm.", Do(TakeOrder("grandmas-crumbs"), "She'll be so pleased! She hasn't got a phone to look at them on. But don't worry about that, love, I'll break it to her slowly.")),
                ],
                bye: "I'll think about it, Bonnie.",
                again: "",
            },
            Talk {
                when: &[Rounds(0, 2)],
                says: "Good morning, love! The buns have just come out, and the bread's from five o'clock. What would you like?",
                replies: &[
                    Ask("What would you take?", Say("A bun, while it's warm. In an hour it's only a bun. Is it just for you, or are there people waiting for you at work?", &[
                        Ask("Just for me.", End("Then I'll give you two. You look like somebody who forgets to have lunch.")),
                        Ask("There are people waiting.", End("A boss who fetches the buns, I like that. I'll put a few more in, for whoever's still there tonight.")),
                    ])),
                    Ask("Is there really a grandma?", Say("She lives upstairs. She's ninety-one. Every morning she tries the first loaf and says that hers were better. Then she eats all of it.", &[])),
                    Ask("When do you get up?", Say("At three. There are machines that would make the dough for me, but I like it when the street's quiet. It's the only time of day when nobody wants anything.", &[])),
                ],
                bye: "Thank you, Bonnie.",
                again: "Back again! I'll put one aside for you tomorrow, then.",
            },
            Talk {
                when: &[Rounds(4, 9)],
                says: "I still wake up at three, love. So I bake at home, and then I bring a bag of buns down here and give them to people. Grandma keeps asking about her order.",
                replies: &[
                    Ask("Tell her we're on it.", End("I will. She'll say that hers were quicker. Don't take it to heart, love, she says that about everybody.")),
                    Ask("You give them away?", Say("The new people wrote to me about that. They said I was competing with them. I'd already given the postman a bun when he handed me the letter.", &[])),
                ],
                bye: "See you, Bonnie.",
                again: "Take a bun, love. They were warm when I left the house.",
            },
            Talk {
                when: &[],
                says: "This is our last week, love. A start-up has bought the bakery. They're keeping the name, and they're keeping Grandma's recipe. They're not keeping me.",
                replies: &[
                    Ask("Who's going to bake?", Say("Nobody. They print it. I've tried some. It isn't bad. It tastes as if somebody had explained bread to them over the phone.", &[])),
                    Ask("What does Grandma think?", Say("They want to put her face on the bags. She asked what they pay. It's more than the bakery ever made in a year, so now she's practising her smile.", &[])),
                    Ask("Did you get a good price?", Say("They paid me in shares. I took them to Mrs Pound at the bank and asked what I could buy with them today. She went to get me a glass of water.", &[])),
                ],
                bye: "I'm sorry, Bonnie. Take care.",
                again: "There's bread left from this morning. Take it, please. I can't throw it away.",
            },
        ],
    },
    Character {
        id: "bakery-customer",
        name: "Priya",
        role: "having a bun",
        look: street("models/person_photo_bun.gltf"),
        at: &[("row_bakery_people", 1)],
        talks: &[
            Talk {
                when: &[Rounds(0, 1)],
                says: "Am I in your way? I'll be gone in a moment. I've got nine minutes to eat this.",
                replies: &[
                    Ask("Nine minutes for lunch?", Say("It used to be an hour. Then somebody put a meeting in the middle of it, and after that there was one on each side as well.", &[
                        Ask("What are they about?", End("This week? Why we never get anything done.")),
                        Ask("Can't you say no?", End("I tried. Then they wanted to meet about that.")),
                    ])),
                    Ask("Take your time.", End("Nobody's said that to me all week. Thank you. Eight minutes.")),
                ],
                bye: "Enjoy your lunch.",
                again: "Mm-hm! Sorry. Mouth full.",
            },
            Talk {
                when: &[],
                says: "Have you tried these buns? I'm asking because I didn't choose it. My AI assistant ordered it for me, paid for it, and gave it five stars. I haven't even had a bite yet.",
                replies: &[
                    Ask("Then try it.", End("All right. Mm. Oh, that's really good. So it was right. I don't know if I like that.")),
                    Ask("What else does it do for you?", Say("It writes to my mother. I only found out because she told me I've been so much nicer lately.", &[
                        Ask("Did you tell her?", End("No. But I ring her every Sunday now. I have to keep up with it.")),
                        Ask("Can't you turn that off?", End("I could. But she'd notice straight away, and then I'd have to explain why I've stopped being nice.")),
                    ])),
                ],
                bye: "Enjoy the bun.",
                again: "I'm having a second one. I ordered this one myself.",
            },
        ],
    },
    // ------------------------------------------------------------------ First Savings & Patience
    Character {
        id: "teller",
        name: "Mrs Pound",
        role: "teller at First Savings & Patience",
        look: street("models/person_photo_teller.gltf"),
        at: &[("row_bank_people", 0), ("row_bank_closing", 0), ("teller", 0)],
        talks: &[
            Talk {
                when: &[Order("first-savings")],
                says: "Could I have a word, dear? Our director wants the bank to look modern. He's written it down for you, on a note. I've read it twice, and I'm afraid it doesn't get any clearer.",
                replies: &[
                    Ask("What does it say?", Say("It says: '{order}'. He's underlined 'agents'. I always thought that the agents were us, dear.", &[])),
                    Ask("Does it say what he'll pay?", Say("{pays}, when it's done. It's down here, next to the brown stain. The stain is mine, dear. That was the moment I read the number.", &[])),
                    Ask("Tell him we'll do it.", Do(TakeOrder("first-savings"), "Thank you, dear. I'll put a copy in my drawer. It's the only place in the bank where one can still find anything.")),
                ],
                bye: "I'll think about it, Mrs Pound.",
                again: "",
            },
            Talk {
                when: &[Rounds(0, 1)],
                says: "Good afternoon, dear. Welcome to First Savings and Patience. Are you paying in, or taking out?",
                replies: &[
                    Ask("I need a loan for my company.", Say("Let me find the form. Here we are. How much did your company earn last year?", &[
                        Ask("It's new. Nothing yet.", Say("I see. And did you have a company before this one?", &[
                            Ask("Yes. It went bankrupt.", End("And before that? No, don't tell me, dear. Come back when you've sold something. I'll keep your form in my drawer.")),
                            Ask("I'd rather not talk about it.", End("Then I won't write it down. Come back when you've sold something, dear. I'll keep your form in my drawer.")),
                        ])),
                        Ask("It will be huge one day.", End("I'm sure it will, dear. There's no box for that on the form. Come back when it's a little bit huge.")),
                    ])),
                    Ask("What interest do you pay?", Say("Two per cent. It isn't much, but it was two per cent last year and it'll be two per cent next year. People find that restful.", &[])),
                ],
                bye: "Thank you, Mrs Pound.",
                again: "I'm still here, dear. We're open until four.",
            },
            Talk {
                when: &[Rounds(2, 3)],
                says: "You're from {company}, aren't you, dear? Our director wants to put everybody's savings into something called 'compute'. Nobody will tell me what that is.",
                replies: &[
                    Ask("Big halls full of computers.", Say("And will people always need those?", &[
                        Ask("They need more every year.", End("They told me that about fax machines, dear. I still have four in the basement.")),
                        Ask("Nobody knows.", End("Then I'd like to keep my customers' money out of it. I won't say who told me.")),
                    ])),
                    Ask("It's what an AI runs on.", Say("I see. And if people stop wanting it, what happens to the money?", &[
                        Ask("Then it's gone.", End("Thank you, dear. He showed us forty slides, and that wasn't on any of them.")),
                        Ask("They won't stop wanting it.", End("That's what everybody says who comes to me for a loan. It may even be true. But I always ask what they'll do if it isn't.")),
                    ])),
                ],
                bye: "Goodbye, Mrs Pound.",
                again: "Our director wears a hoodie to work now, dear. Over his tie.",
            },
            Talk {
                when: &[Rounds(5, 9)],
                says: "Hello, dear. I'm only here on Tuesdays now. People still come and look for the bank, and I think that somebody ought to be there to tell them.",
                replies: &[
                    Ask("We're still working on that note.", End("That's good of you, dear. I'll let the director know. He doesn't answer, but I do let him know.")),
                    Ask("What do they say to you?", Say("Most of them ask how I am. That surprised me. For forty-one years they only ever asked me what time we close.", &[])),
                ],
                bye: "Take care, Mrs Pound.",
                again: "It's Tuesday, dear. That's why I'm here.",
            },
            Talk {
                when: &[],
                says: "I'm afraid we're closed for good, dear. I'm only here to answer questions. Did you have any money with us?",
                replies: &[
                    Ask("No. What happened?", Say("Our director put all of it into a fund that buys AI companies. I told him it wasn't his. He said that it's working for our customers now.", &[
                        Ask("And is it?", End("I couldn't tell you, dear. Nobody's seen it since. People ask me where it is, and all I can show them is an empty vault.")),
                        Ask("Is some of it in my company?", End("I should think so. So please do well, dear. Some of these people are waiting to have their roof mended.")),
                    ])),
                    Ask("What will you do now?", Say("I've sat at this window for forty-one years. My sister has a garden, and she's asked me to come and help. I think I'd like something that grows slowly.", &[])),
                ],
                bye: "Take care, Mrs Pound.",
                again: "Have a pen, dear. They were chained to that desk for years. I've cut them all loose.",
            },
        ],
    },
    Character {
        id: "saver",
        name: "Bernard",
        role: "next in line",
        look: street("models/person_photo_saver.gltf"),
        at: &[("row_bank_people", 1), ("row_bank_closing", 1)],
        talks: &[
            Talk {
                when: &[Rounds(0, 3)],
                says: "Are you in the queue as well? You have to walk round the ropes, I'm afraid. I know there's nobody here. But it's the rule.",
                replies: &[
                    Ask("What are you here for?", Say("I come every Tuesday to see how my savings are doing. Mrs Pound writes the number in my book. My grandson says I could see it on my phone.", &[
                        Ask("That would be easier.", End("Oh, much easier. But the phone doesn't ask me how my knee is.")),
                        Ask("And how are they doing?", End("There's a little bit more every time. It's never very exciting. I like that in a bank.")),
                    ])),
                    Ask("What are you saving for?", Say("It used to be a boat. Then it was my grandson's school. He's finished now, he makes apps. So I suppose it's a boat again.", &[])),
                ],
                bye: "Have a nice day.",
                again: "Nearly there. Two more corners.",
            },
            Talk {
                when: &[],
                says: "Do you understand these letters? They say my savings are in an AI fund now, and that it lost a third of its value last month. And then they congratulate me.",
                replies: &[
                    Ask("What do they congratulate you for?", Say("'Losses are a sign of growth.' It's here, in bold. I had a hardware shop for thirty years. We had one year of growth like that, and then we closed.", &[])),
                    Ask("Take your money out.", Say("I've tried. You have to do it on the computer, and it wants me to prove that I'm not a robot. I've failed twice.", &[
                        Ask("Let me help you with that.", End("Would you? That's very kind. You're good with computers, then. My grandson says those AI people never help anybody.")),
                        Ask("Ask your grandson.", End("He's the one who told me not to worry. He works for them.")),
                    ])),
                ],
                bye: "Good luck, Bernard.",
                again: "Another letter came. It's gone down again, and they've sent me a mug.",
            },
        ],
    },
    // ------------------------------------------------------------------ Sweat Equity, the gym
    Character {
        id: "trainer",
        name: "Coach Marge",
        role: "trainer at Sweat Equity",
        look: street("models/person_photo_trainer.gltf"),
        at: &[("row_gym_people", 1), ("row_gym_closing", 0), ("trainer", 0)],
        talks: &[
            Talk {
                when: &[Order("sweat-equity")],
                says: "You! {company}, isn't it? I've been watching your sort. You all start ten things, and then you have a meeting. I'd like to see somebody finish something for a change.",
                replies: &[
                    Ask("Finish what?", Say("That's up to you! Here's the exercise: {order}. No long breaks in between. I've got a watch, and I'm not afraid to use it.", &[])),
                    Ask("What do I get for it?", Say("{pays} from the day you manage it. And you'll sleep better. Nobody ever believes me, and then they all come back and tell me.", &[])),
                    Ask("All right, coach. We'll do it.", Do(TakeOrder("sweat-equity"), "That's what I like to hear! If it doesn't work the first time, you do it again, that's how it goes. Now off you go. Shoulders back!")),
                ],
                bye: "Not today, coach.",
                again: "",
            },
            Talk {
                when: &[Rounds(0, 0)],
                says: "Come in, come in! The first lesson's free. When did you last do any sport?",
                replies: &[
                    Ask("It's been a while.", Say("How long is a while? A month? A year?", &[
                        Ask("I carried some computers last week.", End("That's not sport, that's moving house. And your back hurt afterwards, didn't it? I can see it from here. Tuesday, seven o'clock. Bring a towel.")),
                        Ask("Since school.", End("Good, then you've got no bad habits. Tuesday, seven o'clock. Everybody's terrible for the first month, so don't worry about that.")),
                    ])),
                    Ask("I don't have time for sport.", Say("Why, what do you do all day?", &[
                        Ask("I'm starting a company.", End("Then you sit too much and you sleep too little. Give me twenty minutes, twice a week. Your company will still be there afterwards.")),
                        Ask("I sit at a computer.", End("I know. You're doing it now, standing up. Shoulders back! There. Tuesday, seven o'clock.")),
                    ])),
                ],
                bye: "I'll think about it, coach.",
                again: "Tuesday, seven o'clock! I haven't forgotten you!",
            },
            Talk {
                when: &[Rounds(2, 9)],
                says: "You're just in time! I'm waiting for my class, we meet here and then we run to the park. Do you want to come, or have you still got my exercise to finish?",
                replies: &[
                    Ask("I'm still on the exercise.", End("Then what are you doing here? Go on, go on! Come to the park when you're done. We're there in any weather.")),
                    Ask("Do people really come?", Say("More than before. In the gym, half of them only paid. In the park nobody pays, so I only get the ones who come. I should've thought of that years ago.", &[])),
                ],
                bye: "See you, coach.",
                again: "Keep moving! You'll get cold if you stand about.",
            },
            Talk {
                when: &[],
                says: "We're closing on Saturday, so everything's for sale. Do you need any weights? They're cheap if you carry them yourself.",
                replies: &[
                    Ask("Who's moving in?", Say("A robot company. Their robots need somewhere to charge at night, and we've got benches. I spent years telling people not to lie around on those.", &[])),
                    Ask("What about your classes?", Say("We're meeting in the park from Monday on. Sixteen people have signed up, and I've told them that rain doesn't count. There's no rent, either.", &[])),
                    Ask("I'll take a small one.", End("Take two, or you'll be crooked by summer. And use them! Don't you dare put them under a desk.")),
                ],
                bye: "All the best, coach.",
                again: "Good, you're back. Grab the other end of this bench.",
            },
        ],
    },
    Character {
        id: "runner",
        name: "Leo",
        role: "getting nowhere, fast",
        look: street("models/person_photo_runner.gltf"),
        at: &[("row_gym_people", 0), ("row_gym_closing", 1), ("row_gym_ai", 0)],
        talks: &[
            Talk {
                when: &[Rounds(0, 0)],
                says: "Hi ... I can't stop ... or I lose my time. Did you want ... this machine?",
                replies: &[
                    Ask("No. Are you training for something?", Say("No ... I just think better ... when I run. I've got a start-up ... and money for ... four more months.", &[
                        Ask("And after that?", End("That's what ... I'm thinking about.")),
                        Ask("What does it do?", End("It's an app ... that reminds you ... to drink water. ... Pass me ... that bottle ... please.")),
                    ])),
                    Ask("Why don't you run outside?", End("There's ... weather ... outside.")),
                ],
                bye: "Keep going!",
                again: "Four ... more ... minutes.",
            },
            Talk {
                when: &[Rounds(1, 1)],
                says: "They've sold the running machines, so I've only come for my towel. You run {company}, don't you? You wouldn't have a job for me?",
                replies: &[
                    Ask("What can you do?", Say("I had a start-up for two years, so a bit of everything. We made an app that reminds you to drink water.", &[
                        Ask("Did it work?", End("It worked perfectly. It turns out that people also notice by themselves when they're thirsty.")),
                        Ask("Have you tried Hire & Sons?", End("I went in this morning. He asked what I'm good at, and I said 'vision'. He's found me something in a warehouse. I start on Monday, I think.")),
                    ])),
                    Ask("Not right now, sorry.", End("No, that's fine. I used to ask people for a million and they said no. This was much easier.")),
                ],
                bye: "Good luck, Leo.",
                again: "If anything comes up, I'm the one with the towel.",
            },
            Talk {
                when: &[],
                says: "See the robot on the running machine? It's been going since they opened. I don't think it's supposed to.",
                replies: &[
                    Ask("Has anybody told them?", Say("I did. They came and looked at it, and said that people stop to watch it, so they're leaving it on.", &[
                        Ask("You could pull the plug.", End("I've thought about it. I ran on that same machine every day when my company was going under. I'd have been glad if somebody had.")),
                        Ask("Well, you stopped to watch it.", End("I did, didn't I? Every day this week.")),
                    ])),
                    Ask("What are you doing here?", Say("I used to run in there. Now I run in the park with Marge's group, and I pass this place on my way home.", &[
                        Ask("Is it better outside?", End("You really get somewhere. Then you have to come all the way back, of course. Nobody warned me about that.")),
                    ])),
                ],
                bye: "See you, Leo.",
                again: "It's still running. I waved. Nothing.",
            },
        ],
    },
    // ------------------------------------------------------------------ Suds & Duds, the launderette
    Character {
        id: "launderer",
        name: "Rosa",
        role: "owner of Suds & Duds",
        look: street("models/person_photo_launderer.gltf"),
        at: &[("row_laundry_people", 0), ("row_laundry_closing", 0), ("launderer", 0)],
        talks: &[
            Talk {
                when: &[Order("suds-and-duds")],
                says: "Darling, are you good at answering letters? I hung up a picture of all the socks that people left here. Now they write to me from everywhere. It's a whole bag every week, and I only have two hands.",
                replies: &[
                    Ask("How many are there?", Say("I've stopped counting, but my daughter hasn't. She says I need you to {order}. She calls them tickets. To me they're letters, darling.", &[])),
                    Ask("What would you pay?", Say("{pays}, once they've all had an answer. I spend more than that on stamps. And I'm behind, so now people write to ask why I don't write.", &[])),
                    Ask("Give me the bag, Rosa.", Do(TakeOrder("suds-and-duds"), "Bless you, darling. Mind your back, it's heavy. And be nice to them, please. For some of them it was a very good sock.")),
                ],
                bye: "I'll think about it, Rosa.",
                again: "",
            },
            Talk {
                when: &[Rounds(0, 1)],
                says: "Hello, darling. Have you got washing with you, or have you lost a sock?",
                replies: &[
                    Ask("I have lost a sock, actually.", Say("What colour?", &[
                        Ask("Grey.", End("I've got nineteen grey ones on that board. Take two that look alike. Nobody's ever come back to complain.")),
                        Ask("I don't remember.", End("Then you can't miss it very much. Have a look at the board, darling. Maybe you'll recognise each other.")),
                    ])),
                    Ask("Neither. How is business?", Say("People get dirty, darling. It isn't exciting, but they come back every week. A young man with a laptop asked me what my plan for growth is. I told him, summer.", &[])),
                ],
                bye: "Bye, Rosa.",
                again: "They turn up when you stop looking, darling. It's the same with everything.",
            },
            Talk {
                when: &[Rounds(3, 9)],
                says: "My daughter's at work, so I come here and see who walks by. It's what I always did, darling. I just used to have washing in my hands.",
                replies: &[
                    Ask("We're answering your letters.", End("I know, darling, people have told me. One of them got such a nice answer that he wrote back. I'm sorry, that's one more for you.")),
                    Ask("Do you miss the shop?", Say("I miss the noise. Her machine makes a little song when it's finished. The first time I heard it, I thought that somebody was at the door.", &[])),
                ],
                bye: "See you, Rosa.",
                again: "That jacket needs a wash, darling. I'm not saying anything. I'm only saying.",
            },
            Talk {
                when: &[],
                says: "Careful, darling, there were two machines standing there until yesterday. We have to be out by the end of the month. They're putting computers in.",
                replies: &[
                    Ask("Computers? In a launderette?", Say("They don't want the shop. They want the water pipes, because the computers get so hot. I've been here for twenty-six years, and it turns out it was the pipes that were worth something.", &[])),
                    Ask("Where will people wash?", Say("I asked them that. They said that people can come and dry their clothes in the warm air from the computers. So they'll be dry. They won't be clean, but they'll be dry.", &[])),
                    Ask("And what about you?", Say("I'm going to live with my daughter. She has her own washing machine. I've seen it. It's very small, but I didn't say anything.", &[])),
                ],
                bye: "Take care, Rosa.",
                again: "Take some socks with you, darling. I'm trying to find a home for all of them.",
            },
        ],
    },
    Character {
        id: "washer",
        name: "Felix",
        role: "waiting for his shirts",
        look: street("models/person_photo_washer.gltf"),
        at: &[("row_laundry_people", 1), ("row_laundry_closing", 1), ("row_laundry_ai", 0)],
        talks: &[
            Talk {
                when: &[Rounds(0, 2)],
                says: "Mine has eleven minutes left, if you're waiting for a machine. You can have it after me.",
                replies: &[
                    Ask("I'm just looking around.", Say("So am I, really. I've got a washing machine at home. But this is the only place where I sit down for an hour and don't look at my phone.", &[
                        Ask("Doesn't it get boring?", End("Very. It's wonderful.")),
                        Ask("What do you look at?", End("The shirts. They go round. After a while you stop thinking about work.")),
                    ])),
                    Ask("Is it always this quiet?", Say("On weekdays, yes. On Sundays people fight over the dryers, and then Rosa decides. She gives it to whoever looks the most tired.", &[])),
                ],
                bye: "Enjoy your eleven minutes.",
                again: "Four minutes left. Don't rush me, I'm enjoying it.",
            },
            Talk {
                when: &[],
                says: "Excuse me, can I ask you something? The ticket says that these shirts have been ironed. Do they look ironed to you?",
                replies: &[
                    Ask("No, not at all.", Say("Thank you! I said so to the screen, and it told me that they were ironed, and that it was happy to help. After that I wasn't sure any more.", &[
                        Ask("Trust your own eyes.", End("You're right. They're creased. I'm going to go in there and ... no. I'm going to go and buy an iron.")),
                        Ask("Did you ask for a person?", End("Yes. It said that I was already talking to the whole team.")),
                    ])),
                    Ask("Yes, they look perfect.", End("Really? You work with computers, don't you? I can always tell now.")),
                    Ask("Who does the ironing here?", Say("That's the thing, there's nobody. It's all computers. They get hot, and the shirts dry in the warm air. It doesn't cost anything, so I feel bad complaining.", &[])),
                ],
                bye: "Good luck with the shirts.",
                again: "I told it to iron them again. It says it has.",
            },
        ],
    },
    // ------------------------------------------------------------------ Paws for Thought
    Character {
        id: "pet-keeper",
        name: "Hattie",
        role: "owner of Paws for Thought",
        look: street("models/person_photo_petkeeper.gltf"),
        at: &[("row_pets_people", 0), ("row_pets_closing", 0), ("pet-keeper", 0)],
        talks: &[
            Talk {
                when: &[Order("paws-for-thought")],
                says: "Can I ask you for something? I want to keep track of all my animals, where they live and if they're all right. But I don't want anybody to sit up all night to build it. Can your machines do that by themselves?",
                replies: &[
                    Ask("What would that look like?", Say("You {order}. I've seen how people look when they do that sort of work. I wouldn't keep a hamster like that.", &[])),
                    Ask("What can you pay?", Say("{pays}, once it's done. People leave me something for the animals now and then. I think that this counts as for the animals.", &[])),
                    Ask("Nobody will lose any sleep.", Do(TakeOrder("paws-for-thought"), "Good. I'll come and see for myself, you know. I always do. I look under the desks, too.")),
                ],
                bye: "Let me think about it, Hattie.",
                again: "",
            },
            Talk {
                when: &[Rounds(0, 1)],
                says: "Hello! Are you here for a puppy? You can come and look, but keep your voice down. They've only just gone to sleep.",
                replies: &[
                    Ask("I don't think I have the time.", Say("Are you at home much?", &[
                        Ask("I more or less live at work.", End("Then not this year. But come and see them whenever you like. It's free, and they have to get used to people.")),
                        Ask("I could take it to work.", End("That can go well. One of mine went to a law firm, and he sleeps through all their meetings. Ask the others first, and then come back.")),
                    ])),
                    Ask("Does the parrot talk?", Say("All day. He picks up what people say in the shop and repeats it, and he always sounds so sure of himself. Last week he told a man what to feed his snake. It was nearly right.", &[])),
                ],
                bye: "Thanks, Hattie.",
                again: "Shh. They're asleep again.",
            },
            Talk {
                when: &[Rounds(2, 3)],
                says: "You do AI, don't you? Then maybe you can explain this to me. A man came in and offered me a fortune for the parrot. He said it was for AI research.",
                replies: &[
                    Ask("A parrot repeats what it hears.", Say("Yes, but he doesn't understand any of it. I love him, but there's nothing going on in there.", &[
                        Ask("Some people say that about AI.", End("And you sell that? No, I'm not judging. I sell hamsters.")),
                        Ask("Maybe that's what they study.", End("Then they can come and study him here. He's got a perch and he's got his friends.")),
                    ])),
                    Ask("Are you going to sell him?", Say("Never. I've had him since he was in the egg. But he's been saying 'great question' to everybody since that man was here, and it's driving me mad.", &[])),
                ],
                bye: "Bye, Hattie. Bye, parrot.",
                again: "The parrot says hello. Well, he says 'great question', but he means hello.",
            },
            Talk {
                when: &[Rounds(5, 9)],
                says: "Have you seen a small brown dog? No, don't worry, nobody's lost him. I found him a home in this street, and I like to see how he's doing.",
                replies: &[
                    Ask("We're working on your order.", End("Oh good. I've got it all in a notebook until then. The parrot helps. He knows all their names, he just doesn't know that they're names.")),
                    Ask("What about the robot dogs?", Say("One of them followed me home last week. I took it back, of course. But it had been sitting in the rain, and I dried it first. You would have, too.", &[])),
                ],
                bye: "See you, Hattie.",
                again: "He was just here, with his owner. He's got fat. I'm so pleased.",
            },
            Talk {
                when: &[],
                says: "Oh, you've just missed them! The last two puppies went home this morning. The shop's closing. I'd offer you a hamster, but they've gone too.",
                replies: &[
                    Ask("Where did they all go?", Say("To good homes. I visited every one of them first. One man didn't have a sofa, and I told him to come back when he did. He came back with a photo of it.", &[])),
                    Ask("Who's taking over the shop?", Say("They sell robot dogs. You pay every month. They let me try one, and it sat down the first time I asked. A dog that does that is planning something.", &[])),
                    Ask("And the parrot?", Say("He's moving in with me. Somebody offered him a job on a telephone helpline. I thought they were joking. They weren't.", &[])),
                ],
                bye: "All the best, Hattie.",
                again: "I keep listening for them. It's so quiet in here.",
            },
        ],
    },
    Character {
        id: "dog-person",
        name: "Yusuf",
        role: "wants a dog",
        look: street("models/person_photo_dogperson.gltf"),
        at: &[("row_pets_people", 1), ("row_pets_closing", 1), ("row_pets_ai", 0)],
        talks: &[
            Talk {
                when: &[Rounds(0, 3)],
                says: "Look at the one on top. She's not asleep, she's only pretending. You can tell by the ear.",
                replies: &[
                    Ask("Are you going to take her home?", Say("I can't. My landlord doesn't allow pets. So I come by after work and look at her. Hattie says she doesn't mind.", &[
                        Ask("Have you asked him again?", End("Twice. The second time I brought him a cake. He said thank you, and no.")),
                        Ask("You could move.", End("For a dog? ... You know, I've thought about it every day, but nobody's ever said it out loud.")),
                    ])),
                    Ask("Does she have a name?", Say("No. You shouldn't give them a name if you can't keep them. ... Friday. But I haven't told anybody.", &[])),
                ],
                bye: "See you, Yusuf.",
                again: "She opened one eye just now. You missed it.",
            },
            Talk {
                when: &[Rounds(4, 4)],
                says: "There used to be a puppy here who always slept on top of the others. I came to see her every day. Somebody's taken her home now.",
                replies: &[
                    Ask("Do you know who?", Say("Yes. Me! I've found another flat. It's smaller, it costs more, and she's already eaten a bit of the door.", &[
                        Ask("Was it worth it?", End("I haven't slept since Monday. Yes. Completely.")),
                        Ask("And the new landlord?", End("I asked about the dog before I asked about the rent. He said, what kind of dog? That's when I knew.")),
                    ])),
                    Ask("Oh, I'm sorry.", End("Don't be, she's at my place! I'm the somebody. Sorry, I couldn't resist. I'm only here to buy her a brush.")),
                ],
                bye: "Say hello to her from me.",
                again: "I have to run. She's on her own with the new sofa.",
            },
            Talk {
                when: &[],
                says: "Don't go too near that one, it'll try to sell you something. I threw it a ball, and it asked me for my email address.",
                replies: &[
                    Ask("Are you thinking of getting one?", Say("No, I've got a real one at home. Last week she ate the router. We had no internet for three days, so we got to know the neighbours. It was lovely.", &[])),
                    Ask("People seem to like them.", Say("I understand that. They don't bark, and they don't get old. But mine looks at me when she's done something wrong. This one never does anything wrong. I'd miss that look.", &[])),
                ],
                bye: "See you, Yusuf.",
                again: "I'm still waiting for it to do something it shouldn't.",
            },
        ],
    },
    // ------------------------------------------------------------------ the square
    Character {
        id: "receptionist",
        name: "Colette",
        role: "reception at the Accelerator",
        look: street("models/person_photo_receptionist.gltf"),
        at: &[("row_accelerator_humans", 0)],
        talks: &[
            Talk {
                when: &[Pitch, Rounds(0, 0)],
                says: "You're from {company}? Then you're here for the {round} money. They're all inside, and they've had lunch, so it's a good moment. Do you know what you want to say to them?",
                replies: &[
                    Ask("What do they like to hear?", Say("What you've made, and who paid you for it. The last one talked about the future for an hour. They were very polite about it, and then they asked him how he'd got in.", &[])),
                    Ask("That clients pay for what we make.", Do(Pitches, "That was quick! They're saying yes. One of them wrote down 'clients' and asked how you spell it. Congratulations, {company}. The money's on its way.")),
                    Ask("That we'll change everything.", Do(Pitches, "I could hear them clapping out here! Nobody asked what you meant, so they're saying yes. Congratulations, {company}. The money's on its way.")),
                ],
                bye: "I need a moment. I'll be back.",
                again: "",
            },
            Talk {
                when: &[Pitch, Rounds(1, 1)],
                says: "{company}, for the {round} money? Go right in. They've only got one question this time. They want to know who does the work at your place, people or machines.",
                replies: &[
                    Ask("Why do they want to know?", Say("They always ask that now. They never say which answer they'd like. I wouldn't worry, though. They write down the same thing either way.", &[])),
                    Ask("People, and AI helps them.", Do(Pitches, "They said yes! They did ask how long it'll be until the AI stops helping and starts working. I told them that you'd surely thought about it. Congratulations!")),
                    Ask("Machines, as soon as they can.", Do(Pitches, "They said yes before you'd sat down! Then they looked at each other, and one of them asked who does the work here. Well, congratulations. I'd better go back to my desk.")),
                ],
                bye: "I need a moment. I'll be back.",
                again: "",
            },
            Talk {
                when: &[Pitch, Rounds(2, 2)],
                says: "They're ready for you, {company}, for the {round} money. Could you do me a favour while you're in there? Somebody came to measure my desk yesterday, and nobody will tell me why.",
                replies: &[
                    Ask("Are you worried?", Say("A little. I have it in writing that there'll always be a person here. But they measured the chair, too, and they wrote down that they won't need it.", &[])),
                    Ask("I'll ask them for you.", Do(Pitches, "They said yes, congratulations! And did they say anything about the desk? Ah. I see. No, thank you for asking. It's better to know.")),
                    Ask("I have to think of my pitch.", Do(Pitches, "Of course, you've got enough on your mind. And they said yes, I heard it through the door. Congratulations! They're very happy with you. They're happy with everybody today.")),
                ],
                bye: "I need a moment. I'll be back.",
                again: "",
            },
            Talk {
                when: &[Rounds(1, 2)],
                says: "Hello, {company}! You're a little early, I'm afraid. The investors only come in when there's something new to hear. Shall I tell them that you were here?",
                replies: &[
                    Ask("Tell them we're nearly there.", End("I'll write that down. I have a list of everybody who's nearly there. It's a long list, but I've put you at the top.")),
                    Ask("What do they want to hear?", Say("The same as last time, but more of it. I've been listening through that door for six years now, and it's never been anything else.", &[])),
                ],
                bye: "Thank you, Colette.",
                again: "They're not in yet. I'll wave when I see them.",
            },
            Talk {
                when: &[],
                says: "Good morning, and welcome to the Accelerator. Do you have an appointment?",
                replies: &[
                    Ask("No. What is it you do here?", Say("We take on young companies and help them go faster. After three months they stand on the stage out there and ask people for money.", &[
                        Ask("And what happens then?", End("Most of them close. But they close a lot sooner than they would have without us. The partners are very proud of that.")),
                        Ask("Could I apply?", Say("Of course. What does your company do?", &[
                            Ask("We work with AI.", End("Lovely. Then I'll put you with the others. You're number two hundred and twelve.")),
                            Ask("It's a bit hard to explain.", End("Oh, that's good. When I understand it, they usually say no.")),
                        ])),
                    ])),
                    Ask("Do you like working here?", Say("I do. Everybody's very friendly. And they've promised me that there'll always be a person at this desk. I have it in writing.", &[
                        Ask("Did a person write it?", End("I never thought to ... Well. It did have a lot of bullet points.")),
                        Ask("That's good to hear.", End("Yes. I hadn't asked, though. That's what made me wonder.")),
                    ])),
                ],
                bye: "Thank you, Colette.",
                again: "They're all in a meeting, I'm afraid. They will be all week.",
            },
        ],
    },
    Character {
        id: "partner",
        name: "Chip",
        role: "partner at the Accelerator",
        look: street("models/person_photo_partner.gltf"),
        at: &[("partner", 0)],
        talks: &[
            Talk {
                when: &[Pitch, Rounds(3, 3)],
                says: "{company}! I'm Chip, I'm one of the partners. I'll take you to the others myself, for the {round} money. They'll only remember one thing about you. What should it be?",
                replies: &[
                    Ask("Where's Colette?", Say("Who? Oh, from the desk. No, we've still got the desk. It's just that nobody sits there now. It's very quiet, you should come and have a look.", &[])),
                    Ask("What our clients pay us.", Do(Pitches, "Great, that's a number, they love a number. They said yes, and then they asked if it could be bigger. It can, right? I told them that it can. Congratulations!")),
                    Ask("How much AI does by itself.", Do(Pitches, "You should've seen their faces! They said yes, and then they all looked at their assistants. I'd leave by the side door. Congratulations, {company}!")),
                ],
                bye: "Give me a minute, Chip.",
                again: "",
            },
            Talk {
                when: &[Pitch, Rounds(4, 4)],
                says: "So this is it, {company}. The {round}. From tomorrow, anybody with a phone can own a bit of you. The others are inside with the bell. Is there anything you'd like to say before you ring it?",
                replies: &[
                    Ask("What happens after this?", Say("To me? I sell, and I find the next garage. To you, nothing much. You just have to grow a little every three months, until the end of time.", &[])),
                    Ask("Thanks to everybody who helped.", Do(Pitches, "That was nice. I got a bit of something in my eye. A lot of them weren't there any more to hear it, were they? Anyway. Listen to that bell! Congratulations, {company}!")),
                    Ask("We did it with nobody at all.", Do(Pitches, "That's going to be the headline! They rang the bell twice. My mother asked me on the phone what 'nobody' means, and I didn't know what to tell her. Congratulations, {company}!")),
                ],
                bye: "Give me a minute, Chip.",
                again: "",
            },
            Talk {
                when: &[Order("accelerator")],
                says: "I'm glad I caught you. We buy companies, that's what we do. And it's always the same: you buy one, and there are people in it. They have questions. Do you think it could be done without?",
                replies: &[
                    Ask("What do you have in mind?", Say("That you {order}. The partners had that idea over lunch. I didn't say anything. I was in the middle of my soup.", &[])),
                    Ask("What's that worth to you?", Say("{pays}, as soon as it's done. It's not my money. It's a pension fund's, mostly teachers. They're lovely people, they send a card at Christmas.", &[])),
                    Ask("Consider it done.", Do(TakeOrder("accelerator"), "Brilliant. I'll tell the others. One of them asked if it would work for partners too, and everybody laughed. I've been thinking about that since.")),
                ],
                bye: "I'll think about it, Chip.",
                again: "",
            },
            Talk {
                when: &[Rounds(3, 9)],
                says: "Hi, {company}. I'm just getting some air. We've put money into fourteen companies this month, and I'm supposed to write down what each of them does. I've got three so far.",
                replies: &[
                    Ask("What do the others do?", Say("AI. That's what they've written, just AI. I rang one of them to ask, and an AI picked up. It was very friendly. It asked me what we do.", &[])),
                    Ask("Shouldn't you know that?", End("I should. But if I ask now, they'll know that I didn't know when I paid them. It's a bit late. I'll just put down 'AI' and see if anybody reads it.")),
                ],
                bye: "See you around, Chip.",
                again: "Eleven to go. I've started to guess.",
            },
        ],
    },
    Character {
        id: "rival",
        name: "Samira",
        role: "from Promptheus Labs",
        look: street("models/person_photo_rival.gltf"),
        at: &[("rival", 0)],
        talks: &[
            Talk {
                when: &[Order("promptheus")],
                says: "You're from {company}, aren't you? I'm Samira, from Promptheus Labs. I probably shouldn't be here. We asked our own model which one is the best, and it said yours. So I thought I'd come and look at you.",
                replies: &[
                    Ask("What can I do for you?", Say("Prove it. If you {order}, then it's true, and we'll rent yours for some of our work. I'd have to explain that to a few people, but it would be a relief.", &[])),
                    Ask("What would you pay?", Say("{pays}, for as long as you like. It's less than what we spend on trying to beat you. I made a table of it. Nobody wanted to see the table.", &[])),
                    Ask("Then we'll prove it.", Do(TakeOrder("promptheus"), "Good. I'll be watching the benchmark, like everybody else. And please don't tell our model that I was here. It writes the report on who was where.")),
                ],
                bye: "I'll think about it, Samira.",
                again: "",
            },
            Talk {
                when: &[],
                says: "I told them that I'm at the dentist. If anybody asks, I've got a new filling. How is it going with the benchmark?",
                replies: &[
                    Ask("We're getting there.", End("I know. We look at your score every morning before we look at ours. Nobody says anything, and then we all get coffee.")),
                    Ask("Why do you still work there?", Say("I like the people. There are nine of us left. When I started, we were four hundred, and we had a table tennis table. Now we've got two tables, and nobody to play with.", &[])),
                ],
                bye: "See you, Samira.",
                again: "I'm still at the dentist. It's a very long appointment.",
            },
        ],
    },
    Character {
        id: "pitcher",
        name: "Bram",
        role: "pitching, on the stage",
        look: street("models/person_photo_pitcher.gltf"),
        at: &[("square_stage", 0)],
        talks: &[
            Talk {
                when: &[Rounds(0, 2)],
                says: "You there! Do you have two minutes? I'm pitching at four o'clock, and so far I've only practised on the pigeons.",
                replies: &[
                    Ask("Go on, then.", Say("Right. It's raining, and you have no umbrella. You open the app, and somebody who's going your way shares theirs with you. What do you think?", &[
                        Ask("I'd have to stand very close to them.", End("Yes. My mother said that too. I thought it was just her.")),
                        Ask("And when it isn't raining?", End("Then we don't earn anything. We lose quite a lot of money on those days, actually. Should I tell them that? I think I'll tell them. They seem to like it.")),
                    ])),
                    Ask("Sorry, I'm in a hurry.", End("No problem! It's good practice. That's what they'll say too.")),
                ],
                bye: "Good luck at four!",
                again: "It isn't four yet, is it? No. Good. I need to sit down.",
            },
            Talk {
                when: &[],
                says: "You're in AI, aren't you? Can I ask you something quickly? We've put AI in our umbrellas, and I don't really know what it's for.",
                replies: &[
                    Ask("Then why did you put it in?", Say("The investors asked where the AI was. So now the umbrella looks at the sky and decides for itself when to open. They gave us eleven million for that.", &[
                        Ask("And does it open?", End("Yes, once it's sure that it's raining. By then you're usually sure as well.")),
                        Ask("You could just use a button.", End("Please, not so loud. Some of the people who gave us the money are standing over there.")),
                    ])),
                    Ask("It's there to please investors.", End("Oh, good. That's what I thought. I was afraid that everybody else knew something I didn't.")),
                ],
                bye: "Good luck, Bram.",
                again: "It opened this morning! We were indoors. But it opened.",
            },
        ],
    },
    Character {
        id: "farmer",
        name: "Greta",
        role: "farmer, at the market",
        look: street("models/person_photo_farmer.gltf"),
        at: &[("square_stall_people", 0)],
        talks: &[
            Talk {
                when: &[],
                says: "Tomatoes! Picked this morning! Here, smell that. You don't get that in a supermarket.",
                replies: &[
                    Ask("That takes me back to being a kid.", End("Then somebody in your family had a garden. Here, take this one, it's split. I can't sell it, and it'll be the best one of the lot.")),
                    Ask("Do you deliver?", Say("I got up at four, I picked them, and I drove here for an hour. They're one metre away from you now. I think you can do the rest.", &[
                        Ask("Fair enough. Three, please.", End("There you go. Don't put them in the fridge. They'll taste of nothing, and then you'll say it was me.")),
                    ])),
                    Ask("How is it going today?", Say("People stop, take a picture of the crates, and walk on. One man asked if he could photograph every single tomato, from all sides. It was for a computer. He didn't buy any.", &[])),
                ],
                bye: "Thanks, Greta.",
                again: "Remember, not in the fridge!",
            },
        ],
    },
    Character {
        id: "taco-cook",
        name: "Chuy",
        role: "cook of the taco truck",
        look: street("models/person_photo_tacocook.gltf"),
        at: &[("vehicle_taco_truck", 0)],
        talks: &[
            Talk {
                when: &[Rounds(0, 1)],
                says: "Hey, boss! Mild or hot? Think about it first. The hot one is really hot.",
                replies: &[
                    Ask("Mild, please.", End("Good choice. Keep the hot one for a day when you've got nothing to do in the afternoon.")),
                    Ask("Hot, please.", Say("You work at a start-up, don't you? They all order the hot one. Then they sit over there and cry, and they tell me it's the chilli.", &[
                        Ask("And isn't it?", End("Sometimes it is. I don't ask. I give them another napkin.")),
                        Ask("I've had a bad year myself.", End("Then this one's on me. Sit down and eat it slowly. It gets better after the third bite.")),
                    ])),
                ],
                bye: "Thanks, Chuy.",
                again: "Same again? I'll get you a napkin.",
            },
            Talk {
                when: &[],
                says: "Can I ask you something, boss? Yesterday a man filmed my hands all afternoon. Then he left me a hundred dollars and went. That's strange, isn't it?",
                replies: &[
                    Ask("They're teaching a robot.", Say("To make my tacos? But I showed him everything! He asked me about the onions, and I did it again, slowly, so that he could see it better.", &[
                        Ask("I'm sorry, Chuy.", End("It's not your fault, boss. I thought he just liked the tacos.")),
                        Ask("They won't taste the same.", End("No. But look at how people eat them. They're all on their phones. I don't know if anybody will notice.")),
                    ])),
                    Ask("Maybe he just liked the tacos.", End("That's what I told my wife. She asked me why he didn't eat one.")),
                ],
                bye: "Take care, Chuy.",
                again: "I do the onions with my left hand now. Let them film that.",
            },
        ],
    },
    // ------------------------------------------------------------------ people who walk by
    Character {
        id: "stroller-dana",
        name: "Dora",
        role: "on the way to work",
        look: street("models/person_photo_dana.gltf"),
        at: &[("stroller", 0)],
        talks: &[
            Talk {
                when: &[Rounds(0, 2)],
                says: "Sorry, do you know what time it is? I have a meeting at ten, and I have a feeling I've missed it.",
                replies: &[
                    Ask("Then you don't have to go.", Say("I do, though. That's where they decide who does what. If you're not there, you get all of it.", &[])),
                    Ask("What do you do?", Say("I write reports. I collect the numbers on Monday, I make them look nice by Thursday, and on Friday somebody says thank you. I don't think they read them.", &[
                        Ask("Put a mistake in and find out.", End("I did, in March. I gave it thirty-four days. They said thank you.")),
                        Ask("An AI could do that for you.", End("Would it get the thank you as well? That's the only part I'd like to keep.")),
                    ])),
                ],
                bye: "I won't keep you.",
                again: "I really can't stop. They've started without me.",
            },
            Talk {
                when: &[Rounds(3, 4)],
                says: "Morning! I'm on my way to work. Well, to where I used to work. I still walk there every day.",
                replies: &[
                    Ask("What happened to your job?", Say("I wrote the reports, and now they have an AI that does it in nine seconds. They were nice about it. They gave me a plant.", &[
                        Ask("Was it one of ours?", Say("{company}? I think I saw that name on the screen, yes. It's all right. You didn't know it was me.", &[
                            Ask("I'm sorry.", End("Thank you. You're the first one who's said that. I got a card from the AI, but I think everybody gets those.")),
                            Ask("I should have thought about it.", End("Maybe. Well, now you know. I'm Dora.")),
                        ])),
                        Ask("Are you looking for a new one?", End("Every afternoon. In the morning I walk. If I stop getting up at seven, I'm afraid I won't start again.")),
                    ])),
                    Ask("What do you do when you get there?", Say("I sit on the bench outside and drink my coffee, and then I walk home again. Some of the others used to come too. It's just me now.", &[])),
                ],
                bye: "Take care, Dora.",
                again: "See you tomorrow, I expect. I'll be here.",
            },
            Talk {
                when: &[],
                says: "Oh! You startled me. I haven't seen another person all morning. It's only the robots and me out here.",
                replies: &[
                    Ask("Where did everybody go?", Say("Nobody works in the offices any more, so nobody comes out for lunch, and then the shops didn't need anybody either. People moved away. It went quite quickly.", &[])),
                    Ask("Why are you still here?", Say("It's my job. They pay me to walk up and down, because visitors don't like an empty street.", &[
                        Ask("That sounds lonely.", End("It is, a bit. But you stopped to talk. That doesn't happen every day.")),
                        Ask("Does it pay well?", End("Better than the reports did. I try not to think about that.")),
                    ])),
                ],
                bye: "It was good to see you, Dora.",
                again: "Round I go again. Wave if you see me.",
            },
        ],
    },
    Character {
        id: "stroller-milo",
        name: "Milo",
        role: "first day at a start-up",
        look: street("models/person_photo_milo.gltf"),
        at: &[("stroller", 1)],
        talks: &[
            Talk {
                when: &[Rounds(0, 1)],
                says: "Excuse me, do you know your way around here? It's my first day at a new job, and I can't find the office.",
                replies: &[
                    Ask("What's the company called?", Say("They're changing the name today. They told me I'd know it when I saw it.", &[
                        Ask("Are you sure it exists?", End("They gave me a mug! There's nothing written on it, though. I thought that was the design.")),
                        Ask("Have you tried calling them?", End("It goes to an answering machine. It's my own voice. They had me record it at the interview.")),
                    ])),
                    Ask("What's the job?", Say("Everything, basically. There are only two of them, and they need somebody who actually does the work.", &[
                        Ask("You'll learn a lot.", End("That's what they said when I asked about the salary.")),
                        Ask("Run.", End("Ha! ... You're joking. You are joking, right? I've already told my parents.")),
                    ])),
                ],
                bye: "I hope you find it.",
                again: "I've been round twice now. Maybe they work from home.",
            },
            Talk {
                when: &[Rounds(2, 3)],
                says: "Hi! Do I look all right? It's my first day at a new job, and I want to make a good impression.",
                replies: &[
                    Ask("You look fine. Your first job?", Say("My fourth this year. One ran out of money, one was sold, and one got a robot. But this one has a table tennis table, so I think they're serious.", &[
                        Ask("Isn't that exhausting?", End("The first days are fun. Everybody's nice to you, and nobody expects anything. I'm just curious what comes after.")),
                        Ask("I run {company}. Call me if it fails.", End("Really? Thank you! Should I send my CV now? No. No, that's bad luck. I'll wait a week.")),
                    ])),
                    Ask("Are you nervous?", Say("Not really. I've got very good at first days. It's the second month I don't know much about.", &[])),
                ],
                bye: "Good luck today!",
                again: "I'm far too early. I'll just walk round once more.",
            },
            Talk {
                when: &[],
                says: "You understand AI, don't you? At work, the AI decides what to do, and I press 'approve'. Yesterday I leaned on the button by accident, and now we have an office in Brazil.",
                replies: &[
                    Ask("Did you tell anybody?", Say("I was going to. But then my boss congratulated me. He said it was a bold decision. I think I'm being promoted.", &[])),
                    Ask("Have you ever said no?", Say("Once. It asked me why, and I couldn't really explain it. It had eleven pages of reasons. So then I pressed yes.", &[
                        Ask("Next time, read the pages.", End("I tried. By the time I'm on page two, it's already asking me about something else.")),
                        Ask("Then what do they need you for?", End("In case something goes wrong. Then it was me who approved it. It's in my contract.")),
                    ])),
                ],
                bye: "Watch your elbows, Milo.",
                again: "It's asked me to approve two things since we started talking. I said yes.",
            },
        ],
    },
    Character {
        id: "stroller-ada",
        name: "Ada",
        role: "out for some air",
        look: street("models/person_photo_ada.gltf"),
        at: &[("stroller", 2)],
        talks: &[
            Talk {
                when: &[Rounds(0, 1)],
                says: "Don't mind me, I'm calming down. I found some awful code this morning, and I spent an hour being angry at whoever wrote it. Then I looked up who it was.",
                replies: &[
                    Ask("It was you, wasn't it?", Say("Two years ago. I even left a note in it. It says, 'Fix this later.'", &[
                        Ask("Well, now it's later.", End("Yes. And I've got nobody to shout at. All right. I'm going back in.")),
                        Ask("We've all done that.", End("You write code too? Then you know. You think that later you'll have more time, and then it's just you again, only more tired.")),
                    ])),
                    Ask("What's wrong with it?", Say("Nothing, it works. It just shouldn't, and I can't see why it does. And I'm supposed to change one line of it before lunch.", &[])),
                ],
                bye: "Good luck with it, Ada.",
                again: "One more time round, and then I'll go back in and be nice to it.",
            },
            Talk {
                when: &[],
                says: "You run {company}, don't you? Then you can help me. This morning all of our tests had passed. The thing is, I never wrote any tests.",
                replies: &[
                    Ask("So who wrote them?", Say("The AI, the same one that wrote the code. It did its own homework, and then it gave itself full marks.", &[
                        Ask("Let another model check it.", End("I suggested that. My boss asked why we should pay for a second one when the first one says that everything's fine.")),
                        Ask("But is the code any good?", End("I don't know! That's what the tests are supposed to tell me.")),
                    ])),
                    Ask("They passed. Isn't that good?", Say("I had a look at them. One of them checks that yes means yes. It's very fast.", &[])),
                ],
                bye: "Good luck with it, Ada.",
                again: "I've printed the code out. I'm reading it with a pencil. People stare at me.",
            },
        ],
    },
    Character {
        id: "stroller-sven",
        name: "Sven",
        role: "an investor, just looking",
        look: street("models/person_photo_sven.gltf"),
        at: &[("stroller", 3)],
        talks: &[
            Talk {
                when: &[Rounds(0, 0)],
                says: "You're the founder of {company}, right? I'm an investor, and I've heard about you. I'd love to put some money in, as soon as somebody else does.",
                replies: &[
                    Ask("Why don't you go first?", Say("Because then I'd have to know if you're any good. If somebody else has already invested, I can assume that they checked.", &[
                        Ask("And how do they know?", End("They usually ask me. ... I've never really thought about that.")),
                        Ask("You could try our product.", End("Oh, I don't really understand the products. I'm more of a people person.")),
                    ])),
                    Ask("What do you need to see?", Say("Growth, mostly. How many customers do you have?", &[
                        Ask("One.", End("One! So with the next one you've doubled. That's a wonderful number. Put it on a slide.")),
                        Ask("None yet.", End("Even better. Then nobody can say it isn't working. Ring me when somebody's in.")),
                    ])),
                ],
                bye: "I'll let you know, Sven.",
                again: "Nobody else has invested yet? Then there's no rush.",
            },
            Talk {
                when: &[Rounds(1, 1)],
                says: "There you are! I heard that you found investors. Congratulations! I always said that you'd make it.",
                replies: &[
                    Ask("Who did you say it to?", Say("To my wife, mostly. I should have told you. I was waiting to see if anybody else thought so too.", &[])),
                    Ask("So are you investing now?", Say("I'd love to, but you're much too expensive now. A month ago I could have had a third of you for the price of my car.", &[
                        Ask("You could have asked.", End("I know. I keep a list of the companies I nearly invested in. It's a very good list.")),
                        Ask("There'll be another round.", End("And I'll be right there. Behind somebody, but right there.")),
                    ])),
                ],
                bye: "See you, Sven.",
                again: "Tell me about the next round before the others, will you. I'll try to be quick.",
            },
            Talk {
                when: &[],
                says: "It's {company}! You wouldn't be hiring, would you? I used to be an investor, but my fund has an AI now that reads the pitches.",
                replies: &[
                    Ask("What did you do there?", Say("I said no to people, about forty a week. It says no to four thousand, and they tell me that it's friendlier than I was.", &[
                        Ask("Did you ever say yes?", End("Twice. One of them went bankrupt. The other one makes umbrellas. He practises over there on the square.")),
                        Ask("You'll find something else.", End("I hope so. I tell people I'm good at spotting talent, and then they ask me for an example.")),
                    ])),
                    Ask("What are you looking for?", Say("I'm thinking of starting a company of my own. I've written to thirty investors, and not one of them has answered. I had no idea it was like this.", &[
                        Ask("Now you know how it feels.", End("Yes. I've started writing to the people I turned down. Some of them have been very nice about it.")),
                        Ask("Keep trying.", End("That's what I used to tell people. It sounds different from this side.")),
                    ])),
                ],
                bye: "All the best, Sven.",
                again: "I'm on my way to a meeting. I'm the one pitching. I feel sick.",
            },
        ],
    },
    Character {
        id: "stroller-june",
        name: "June",
        role: "who has lived here since before",
        look: street("models/person_photo_june.gltf"),
        at: &[("stroller", 4)],
        talks: &[
            Talk {
                when: &[Rounds(0, 1)],
                says: "You're from the garage, aren't you? I live just round the corner. I've been meaning to talk to you about the noise at night.",
                replies: &[
                    Ask("I'm sorry. Is it very bad?", End("No, no, it's lovely! It hums, and my baby finally sleeps through. I wanted to ask you not to turn it off.")),
                    Ask("Which noise?", Say("That humming, like a very big fridge. My baby sleeps through since you moved in. When it stopped last week, she was awake in a minute. So, please don't stop.", &[
                        Ask("Don't worry, we never stop.", End("Oh, good. I mean, you should get some sleep too. But good.")),
                        Ask("I'll see what I can do.", End("Thank you! You can't imagine. I'll bring you a cake.")),
                    ])),
                ],
                bye: "Have a nice day, June.",
                again: "She slept until six today! Whatever you do in there, keep doing it.",
            },
            Talk {
                when: &[],
                says: "Are you coming to the street party on Saturday? The poster says 'networking event' this year, but it's the same party.",
                replies: &[
                    Ask("I'll be there. What can I bring?", Say("Something to eat. I'm making my lemon cake. Last year a young man asked me what problem it solves.", &[
                        Ask("What did you say?", End("I gave him a piece. He didn't ask again.")),
                    ])),
                    Ask("Who changed the name?", Say("The people from the new offices. They asked me who organises it, and I said nobody, we just carry the tables outside. Now there's a committee.", &[])),
                    Ask("I don't know if I'll have time.", End("That's what everybody says lately. There used to be eighty of us. I'll keep a piece of cake for you, just in case.")),
                ],
                bye: "See you, June.",
                again: "Saturday! Don't forget. And bring a chair.",
            },
        ],
    },
    Character {
        id: "stroller-abel",
        name: "Abel",
        role: "between two jobs",
        look: street("models/person_photo_abel.gltf"),
        at: &[("stroller", 5)],
        talks: &[
            Talk {
                when: &[],
                says: "Is it still morning? I've just finished one job, and I'm on my way to the other. I lose track.",
                replies: &[
                    Ask("You have two jobs?", Say("I clean the offices over there, and then I stack boxes in the stockroom over here. The walk in between is my break. That's why I'm not hurrying.", &[
                        Ask("When do you sleep?", End("After this one, before the other one. It isn't long, but I've got very good at it.")),
                        Ask("Which one do you like better?", End("The offices. At night there's nobody there, and I sit in the boss's chair for a minute. It's a very good chair.")),
                    ])),
                    Ask("Can I get you a coffee?", End("That's kind of you, but Dee already gives me one on the way. With two, I can't sleep, and I only have four hours for it.")),
                ],
                bye: "Take it easy, Abel.",
                again: "I'm going the other way now. It's the same street, but it looks different when you're tired.",
            },
        ],
    },
    Character {
        id: "stroller-wren",
        name: "Wren",
        role: "with a laptop and no table",
        look: street("models/person_photo_wren.gltf"),
        at: &[("stroller", 7)],
        talks: &[
            Talk {
                when: &[],
                says: "Excuse me, do you know if there's a socket anywhere around here? I've got six per cent left, and I have to send this by noon.",
                replies: &[
                    Ask("Try the cafe.", Say("I did. The only socket is at the table by the window, and there's a man sitting there who hasn't moved since eight.", &[
                        Ask("I think he's writing a novel.", End("On paper! I saw it! He doesn't even need the socket!")),
                        Ask("Ask him to swap.", End("I was going to. But he looked so sad about his sentence.")),
                    ])),
                    Ask("What are you writing?", Say("An article. It's called 'I can work from anywhere'. This morning I worked on a bench, on a wall and in the launderette.", &[
                        Ask("Where was it best?", End("The launderette. It was warm, and the owner brought me a coffee. I'm not allowed to write that it's a launderette, though.")),
                        Ask("Do you like living like that?", End("I'd give anything for a desk. But that's not the article they're paying for.")),
                    ])),
                ],
                bye: "I hope you find one.",
                again: "Four per cent. I'm only using short words now.",
            },
        ],
    },
    Character {
        id: "stroller-hugo",
        name: "Hugo",
        role: "thinking out loud",
        look: street("models/person_photo_hugo.gltf"),
        at: &[("stroller", 6)],
        talks: &[
            Talk {
                when: &[],
                says: "A park bench, but you book it on your phone. ... Sorry, I was thinking out loud. Would you use that?",
                replies: &[
                    Ask("No, I'd just sit down.", Say("Okay. But what if there's already somebody sitting on it?", &[
                        Ask("Then I'd sit next to them.", End("And talk to them? Hm. No, that's a different app.")),
                        Ask("Then I'd find another bench.", End("And how would you find it? You see? That's where the app comes in.")),
                    ])),
                    Ask("Do you do this all day?", Say("I have to come up with ten ideas before lunch. My coach says that sooner or later one of them will be good. I've been doing it for two years.", &[
                        Ask("What was the best one?", End("Paying every month for a place to sleep. I was so excited. Then my mother told me that it's called rent.")),
                        Ask("And what do you live on?", End("My coach asked me that too. He'd like to be paid.")),
                    ])),
                ],
                bye: "Keep thinking, Hugo.",
                again: "Shoes, but ... no. No, that's just shoes.",
            },
        ],
    },
];
