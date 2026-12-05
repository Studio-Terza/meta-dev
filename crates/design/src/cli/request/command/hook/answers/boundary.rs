use std::collections::BTreeSet;

use design_messages::{Quote, Said};
use json_ports::{Decode, Json};
use newtype::Wrapping;
use transcript_ports::{Body, Uuid};

use claude_ports::{Prompt, Reply};
use console_ports::Shown;

use crate::cli::Count;
use crate::cli::request::Place;
use crate::cli::request::ignored::Ignored;
use invariants::Ignoring;

#[derive(Debug)]
pub struct Asked {
    question: Body,
    moment: Moment,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::IntoStaticStr)]
pub(crate) enum Moment {
    #[strum(serialize = "An AI agent just ended its turn with this message to its owner:")]
    Stopping,
    #[strum(serialize = "An AI agent is about to send this brief or message to another agent, who will act on it:")]
    Briefing,
}

#[derive(Debug)]
pub struct Reading {
    chunks: Vec<Vec<Said>>,
    prompts: Vec<Prompt>,
}

#[derive(Debug, serde::Deserialize)]
struct Picked {
    uuid: Uuid,
    #[serde(alias = "body")]
    quote: Body,
}

#[derive(Debug, PartialEq)]
pub struct Answers {
    quotes: Vec<Quote>,
    unread: Unread,
}

#[derive(Debug)]
pub struct Parts {
    pub kept: BTreeSet<Uuid>,
    pub unread: Unread,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unread {
    failed: Count,
    asked: Count,
}

#[derive(Clone, Copy, Debug)]
pub struct Replied<'reply>(&'reply Reply);

impl Asked {
    const SELECTING: &'static str = "Below is a JSON list of earlier messages from the owner, each with its uuid, \
                                     its timestamp, its body and, when it replied to the lead, the lead's message \
                                     it answered.\nList every passage that bears on the message: an earlier answer \
                                     to anything it asks, a decision, rule, preference or instruction it should \
                                     follow, or the next step the owner set. A missed passage costs far more than \
                                     an extra one, so when unsure, include it.\nReply with JSON only, no prose and \
                                     no code fence: a list of {\"uuid\": the full uuid of the message, \"quote\": an \
                                     excerpt of its body copied exactly, character for character, one or two \
                                     sentences}. Reply [] if none bear on it.";

    pub fn new(said: &Body, moment: Moment) -> Asked {
        Asked { question: said.clone(), moment }
    }

    pub fn reading(&self, history: &[Said], scratch: &Place) -> Reading {
        let whole = self.said(history);
        let shards = whole.read().len().div_ceil(Reading::FITS).max(1);
        let size = history.len().div_ceil(shards).max(1);
        let chunks: Vec<Vec<Said>> = history.chunks(size).map(<[Said]>::to_vec).collect();
        let prompts = chunks.iter().map(|chunk| Prompt::new(&self.said(chunk).read(), scratch.inner())).collect();
        Reading { chunks, prompts }
    }

    fn said(&self, history: &[Said]) -> Shown {
        let json = Json::Compact.written(&history).ignoring(Ignored::Unencoded).unwrap_or_default();
        let moment: &'static str = self.moment.into();
        Shown::said(format!("{moment}\n{}\n\n{}\n\n{json}", self.question, Asked::SELECTING))
    }
}

impl Reading {
    const WINDOW: usize = 1_000_000;
    const BYTES_PER_TOKEN: usize = 2;
    const FITS: usize = Reading::WINDOW * Reading::BYTES_PER_TOKEN;

    pub fn prompts(&self) -> &[Prompt] {
        &self.prompts
    }

    pub fn quoted(&self, heard: &[Option<Reply>]) -> Vec<Option<Vec<Quote>>> {
        self.chunks.iter().zip(heard).map(|(chunk, read)| Answers::quoted(read.as_ref()?, chunk)).collect()
    }
}

impl Unread {
    pub fn of<T>(read: &[Option<T>]) -> Unread {
        let failed = read.iter().filter(|each| each.is_none()).count();
        Unread { failed: Count::new(failed), asked: Count::new(read.len()) }
    }

    pub fn failed(self) -> Count {
        self.failed
    }
}

impl Replied<'_> {
    const OPEN: char = '[';
    const CLOSE: char = ']';

    pub fn listed<T: Decode>(self) -> Option<Vec<T>> {
        Json::read(self.braced().read()).ignoring(Ignored::Unpicked)
    }

    fn braced(self) -> Shown {
        let letters: Vec<char> = self.0.as_ref().chars().collect();
        let start = letters.iter().position(|letter| *letter == Self::OPEN).unwrap_or(letters.len());
        let end = letters.iter().rposition(|letter| *letter == Self::CLOSE).map_or(start, |last| last + 1);
        Shown::said(letters.get(start..end).unwrap_or_default().iter().collect::<String>())
    }
}

impl Answers {
    pub fn quoted(reply: &Reply, candidates: &[Said]) -> Option<Vec<Quote>> {
        let picked: Vec<Picked> = Replied(reply).listed()?;
        let quoted =
            picked.iter().filter_map(|pick| candidates.iter().find_map(|said| said.quoted(&pick.uuid, &pick.quote)));
        Some(quoted.collect())
    }

    pub fn found(quotes: Vec<Quote>, unread: Unread) -> Answers {
        Answers { quotes, unread }
    }

    pub fn none() -> Answers {
        Answers::found(Vec::new(), Unread::of::<Quote>(&[]))
    }

    pub fn parts(self) -> Parts {
        Parts { kept: self.quotes.iter().map(AsRef::<Uuid>::as_ref).cloned().collect(), unread: self.unread }
    }
}

impl Answers {
    const HEADING: &'static str = "Earlier owner words bearing on this, as JSON lines:";

    pub fn shown(self) -> Option<Shown> {
        let heading = self.quotes.first().map(|_first| format!("{}\n", Answers::HEADING))?;
        let lines = self.quotes.iter().filter_map(|quote| Json::Compact.written(quote).ignoring(Ignored::Unencoded));
        Some(Shown::said(lines.fold(heading, |shown, line| format!("{shown}{line}\n"))))
    }
}
