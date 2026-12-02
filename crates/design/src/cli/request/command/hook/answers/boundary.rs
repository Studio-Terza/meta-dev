use std::collections::BTreeSet;
use std::fmt;
use std::ops::Not;

use design_messages::{Quote, Said, Unabridged};
use json_ports::{Decode, Json};
use newtype::Wrapping;
use transcript_ports::{Body, Uuid};

use claude_ports::{Prompt, Reply};
use console_ports::Shown;

use crate::cli::request::Place;
use crate::cli::request::ignored::Ignored;
use invariants::Ignoring;

#[derive(Debug)]
pub struct Asked {
    question: Body,
    moment: Moment,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    Stopping,
    Briefing,
}

#[derive(Debug)]
pub struct Reading<'history> {
    chunks: Vec<&'history [Said]>,
    prompts: Vec<Prompt>,
}

#[derive(Debug)]
pub struct Trimming<'asked> {
    asked: &'asked Asked,
    quotes: Vec<Shown>,
}

#[derive(Debug, serde::Deserialize)]
struct Picked {
    uuid: Uuid,
    quote: Body,
}

#[derive(Debug, PartialEq)]
pub struct Answers(Vec<Quote>);

#[derive(Debug)]
pub struct Selecting<'asked> {
    asked: &'asked Asked,
    shown: Vec<Shown>,
}

#[derive(Clone, Copy, Debug)]
pub struct Replied<'reply>(&'reply Reply);

impl Asked {
    pub fn new(said: &Body, moment: Moment) -> Asked {
        Asked { question: said.clone(), moment }
    }

    fn selecting(&self, shown: &[impl fmt::Display]) -> Selecting<'_> {
        Selecting { asked: self, shown: shown.iter().map(Shown::said).collect() }
    }

    pub fn reading<'history>(&self, history: &'history [Said], scratch: &Place) -> Reading<'history> {
        let chunks: Vec<&[Said]> = history.chunks(Reading::CHUNK).collect();
        let prompts = chunks
            .iter()
            .map(|chunk| {
                let whole: Vec<Unabridged<'_>> = chunk.iter().map(Unabridged::from).collect();
                Prompt::new(&self.selecting(&whole), scratch.inner())
            })
            .collect();
        Reading { chunks, prompts }
    }

    pub fn trimming(&self, quotes: &[Quote]) -> Trimming<'_> {
        Trimming {
            asked: self,
            quotes: quotes
                .iter()
                .zip(1..)
                .map(|(quote, number)| Shown::said(format_args!("{number}. {quote}")))
                .collect(),
        }
    }
}

impl Reading<'_> {
    const CHUNK: usize = 300;

    pub fn prompts(&self) -> &[Prompt] {
        &self.prompts
    }

    pub fn quoted(&self, heard: &[Option<Reply>]) -> Vec<Vec<Quote>> {
        self.chunks
            .iter()
            .zip(heard)
            .map(|(chunk, read)| read.as_ref().map_or_default(|reply| Answers::quoted(reply, chunk)))
            .collect()
    }
}

impl Replied<'_> {
    const OPEN: char = '[';
    const CLOSE: char = ']';

    pub fn listed<T: Decode>(self) -> Vec<T> {
        Json::read(self.braced().read()).ignoring(Ignored::Unpicked).unwrap_or_default()
    }

    fn braced(self) -> Shown {
        let letters: Vec<char> = self.0.as_ref().chars().collect();
        let start = letters.iter().position(|letter| *letter == Self::OPEN).unwrap_or(letters.len());
        let end = letters.iter().rposition(|letter| *letter == Self::CLOSE).map_or(start, |last| last + 1);
        Shown::said(letters.get(start..end).unwrap_or_default().iter().collect::<String>())
    }
}

impl Answers {
    const KEPT: usize = 8;

    pub fn kept(reply: &Reply, quotes: &[Quote]) -> Option<Answers> {
        let named: BTreeSet<usize> = Replied(reply).listed::<usize>().into_iter().collect();
        let kept: Vec<Quote> = quotes
            .iter()
            .zip(1..)
            .filter(|(_quote, number)| named.contains(number))
            .map(|(quote, _number)| quote.clone())
            .take(Answers::KEPT)
            .collect();
        kept.is_empty().not().then_some(Answers(kept))
    }

    pub fn quoted(reply: &Reply, candidates: &[Said]) -> Vec<Quote> {
        let picked: Vec<Picked> = Replied(reply).listed();
        picked
            .iter()
            .filter_map(|pick| candidates.iter().find_map(|said| said.quoted(&pick.uuid, &pick.quote)))
            .collect()
    }
}

impl fmt::Display for Selecting<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}\n{}\n\n\
             Below are earlier messages from the owner, each headed by [uuid timestamp].\n\
             List every passage that bears on the message: an earlier answer to anything it asks, a decision, rule, preference or instruction it should follow, or the next step the owner set. A missed passage costs far more than an extra one, so when unsure, include it.\n\
             Reply with JSON only, no prose and no code fence: a list of {{\"uuid\": the full uuid from the header, \"quote\": an excerpt of that message copied exactly, character for character, one or two sentences}}. Reply [] if none bear on it.\n\n{}",
            self.asked.moment,
            self.asked.question,
            self.shown.iter().map(Shown::read).collect::<Vec<&str>>().join("\n\n")
        )
    }
}

impl fmt::Display for Trimming<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}\n{}\n\n\
             Below, numbered, are passages the owner wrote earlier, each with its message uuid and timestamp.\n\
             Keep only the passages the agent needs now: an earlier answer to what it asks, or a decision, rule, preference or next step that bears directly on what it says it will do. Keep at most {}.\n\
             Reply with JSON only, no prose and no code fence: a list of passage numbers, such as [3, 1]. Reply [] if none bear on it.\n\n{}",
            self.asked.moment,
            self.asked.question,
            Answers::KEPT,
            self.quotes.iter().map(Shown::read).collect::<Vec<&str>>().join("\n")
        )
    }
}

impl fmt::Display for Moment {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Moment::Stopping => "An AI agent just ended its turn with this message to its owner:",
            Moment::Briefing => {
                "An AI agent is about to send this brief or message to another agent, who will act on it:"
            }
        })
    }
}

impl fmt::Display for Answers {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "Earlier owner words bearing on this:")?;
        self.0.iter().try_for_each(|quote| writeln!(formatter, "{quote}"))
    }
}
