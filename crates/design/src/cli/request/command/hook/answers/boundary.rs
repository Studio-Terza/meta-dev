use std::collections::BTreeSet;
use std::{fmt, iter};

use design_messages::{Quote, Said};
use json_derive::{Ours, Shaped};
use json_ports::Json;
use newtype::Newtype;
use newtype_derive::{Display, Newtype};
use pipeline::Measure;
use transcript_ports::{Body, Uuid};

use claude_ports::{Listed, Model, Prompt, Unreplied};
use console_ports::Shown;
use dispatch_ports::Unanswered;

use super::super::plot::Plot;
use crate::cli::Count;
use crate::cli::request::ignored::Ignored;
use invariants::Ignoring;

#[derive(Debug)]
pub struct Asked {
    question: Body,
}

#[derive(Debug)]
pub struct Reading {
    chunks: Vec<Vec<Said>>,
    prompts: Vec<Prompt<Picked>>,
}

#[derive(Shaped, serde::Deserialize, Clone, Debug)]
pub struct Picked {
    uuid: Uuid,
    quote: Body,
}

#[derive(Debug, PartialEq)]
pub struct Answers {
    quotes: Vec<Quote>,
    unread: Unread,
    shelves: Vec<Shelf>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shelf {
    heading: Heading,
    quotes: Vec<Uuid>,
}

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq)]
pub struct Heading(String);

pipeline::measured! {
    #[derive(Ours, Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    pub struct Unread {
        unrun: Count,
        malformed: Count,
        errored: Count,
        unsucceeded: Count,
        unlisted: Count,
    }
}

impl Asked {
    const STOPPED: &'static str = "An AI agent just ended its turn with this message to its owner:";
    const SELECTING: &'static str = "Below is a JSON list of earlier messages from the owner, each with its uuid, \
                                     its timestamp, its body and, when it replied to the lead, the lead's message \
                                     it answered.\nList every passage that bears on the message: an earlier answer \
                                     to anything it asks, a decision, rule, preference or instruction it should \
                                     follow, or the next step the owner set. A missed passage costs far more than \
                                     an extra one, so when unsure, include it. Quote one or two sentences of the \
                                     message's body, copied exactly, character for character.";

    pub fn new(said: &Body) -> Asked {
        Asked { question: said.clone() }
    }

    pub fn reading(&self, history: &[Said], plot: &Plot) -> Reading {
        let whole = self.said(history);
        let shards = whole.read().len().div_ceil(Reading::FITS).max(1);
        let size = history.len().div_ceil(shards).max(1);
        let chunks: Vec<Vec<Said>> = history.chunks(size).map(<[Said]>::to_vec).collect();
        let prompts = chunks.iter().map(|chunk| plot.prompt(&self.said(chunk).read(), Model::Haiku)).collect();
        Reading { chunks, prompts }
    }

    fn said(&self, history: &[Said]) -> Shown {
        let json = Json::Compact.written(&history).ignoring(Ignored::Unencoded).unwrap_or_default();
        Shown::said(format!("{self}\n\n{}\n\n{json}", Asked::SELECTING))
    }
}

impl fmt::Display for Asked {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}\n{}", Asked::STOPPED, self.question)
    }
}

impl Reading {
    const WINDOW: usize = 1_000_000;
    const BYTES_PER_TOKEN: usize = 2;
    const FITS: usize = Reading::WINDOW * Reading::BYTES_PER_TOKEN;

    pub fn prompts(&self) -> &[Prompt<Picked>] {
        &self.prompts
    }

    pub fn quoted(&self, heard: Vec<Result<Listed<Picked>, Unanswered<Unreplied>>>) -> Answers {
        let unread = Unread::total(heard.iter().map(Unread::heard));
        let quoted = self.chunks.iter().zip(heard).flat_map(|(chunk, reply)| {
            let picked = reply.ignoring(Ignored::Unreplied).into_iter().flatten();
            picked.filter_map(|pick| chunk.iter().find_map(|said| said.quoted(&pick.uuid, &pick.quote)))
        });
        Answers::found(quoted.collect(), unread)
    }
}

impl Unread {
    pub fn heard<Item>(reply: &Result<Listed<Item>, Unanswered<Unreplied>>) -> Unread {
        let one = Count::new(1);
        match reply {
            Ok(_listed) => Unread::default(),
            Err(Unanswered::Unrun) => Unread { unrun: one, ..Unread::default() },
            Err(Unanswered::Unheard(Unreplied::Malformed(_malformed))) => {
                Unread { malformed: one, ..Unread::default() }
            }
            Err(Unanswered::Unheard(Unreplied::Errored)) => Unread { errored: one, ..Unread::default() },
            Err(Unanswered::Unheard(Unreplied::Unsucceeded)) => Unread { unsucceeded: one, ..Unread::default() },
            Err(Unanswered::Unheard(Unreplied::Unlisted)) => Unread { unlisted: one, ..Unread::default() },
        }
    }

    pub fn summed(self) -> Count {
        Count::total([self.unrun, self.malformed, self.errored, self.unsucceeded, self.unlisted])
    }
}

impl Answers {
    pub fn found(quotes: Vec<Quote>, unread: Unread) -> Answers {
        Answers { quotes, unread, shelves: Vec::new() }
    }

    pub fn none() -> Answers {
        Answers::found(Vec::new(), Unread::default())
    }

    pub fn injected(&self) -> Count {
        Count::new(self.uuids().len())
    }

    pub fn missed(&self, judging: Unread) -> Unread {
        self.unread.joined(judging)
    }

    fn uuids(&self) -> BTreeSet<&Uuid> {
        self.quotes.iter().map(AsRef::<Uuid>::as_ref).collect()
    }
}

impl Answers {
    const JUDGING: &'static str = "Below, as JSON lines, are excerpts of the owner's earlier messages that a search \
                                   showed the agent beside its message.\nJudge each excerpt on its own: does it \
                                   bear on the message, as an earlier answer to anything it asks, a decision, rule, \
                                   preference or instruction it should follow, or the next step the owner set?\nList \
                                   the uuids of the excerpts that bear on it.";

    pub fn judge(&self, asked: &Asked, plot: &Plot) -> Option<Prompt<Uuid>> {
        let lines = self.quotes.iter().filter_map(|quote| Json::Compact.written(quote).ignoring(Ignored::Unencoded));
        let excerpts = lines.map(|line| format!("{line}\n")).collect::<Vec<String>>().concat();
        let judging = format!("{asked}\n\n{}\n\n{excerpts}", Answers::JUDGING);
        self.quotes.first().map(|_first| plot.prompt(&judging, Model::Opus))
    }

    pub fn bearing(&self, listed: impl IntoIterator<Item = Uuid>) -> Count {
        let shown = self.uuids();
        let bearing: BTreeSet<Uuid> = listed.into_iter().filter(|uuid| shown.contains(uuid)).collect();
        Count::new(bearing.len())
    }
}

impl Answers {
    const HEADING: &'static str = "Earlier owner words bearing on this, by level, then by ruling; each is its message's short uuid, the day it \
         was said and the words verbatim:";
    const UNFILED: &'static str = "unfiled";

    #[must_use]
    pub fn shelved(self, shelves: Vec<Shelf>, searching: Unread) -> Answers {
        Answers { shelves, unread: searching.joined(self.unread), ..self }
    }

    pub fn shown(self) -> Option<Shown> {
        let heading = self.quotes.first().map(|_first| format!("{}\n", Answers::HEADING))?;
        let home =
            |quote: &Quote| self.shelves.iter().position(|shelf| shelf.quotes.contains(AsRef::<Uuid>::as_ref(quote)));
        let section = |at: Option<usize>, titled: &Heading| {
            let lines = self.quotes.iter().filter(|quote| home(quote) == at);
            let shown = lines.map(|quote| format!("  {}\n", quote.cited())).collect::<Vec<String>>().concat();
            shown.chars().next().map(|_first| format!("{titled}\n{shown}"))
        };
        let shelved = self.shelves.iter().enumerate().filter_map(|(at, shelf)| section(Some(at), &shelf.heading));
        let unfiled = section(None, &Heading::new(Answers::UNFILED.to_owned()));
        let shown = iter::once(heading).chain(shelved).chain(unfiled).collect::<Vec<String>>().concat();
        Some(Shown::said(shown))
    }
}

impl Shelf {
    pub fn new(heading: Heading, quotes: Vec<Uuid>) -> Shelf {
        Shelf { heading, quotes }
    }
}
