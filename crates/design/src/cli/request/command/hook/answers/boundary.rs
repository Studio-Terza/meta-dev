use std::collections::{BTreeMap, BTreeSet};

use claude_ports::{Model, Prompt, Reply, Unreplied};
use console_ports::Shown;
use design_messages::{Quote, Said};
use dispatch_ports::Unanswered;
use file_ports::{Joint, Location, Text};
use invariants::Ignoring;
use json_derive::Ours;
use newtype_derive::{Display, Measure, Newtype};
use number_ports::{Count, Ordinal};
use pipeline::Measure;
use transcript_ports::{Body, Uuid};

use super::super::asking::{Asking, Stopped, Task};
use crate::cli::Missed;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Encoded, Place};

#[derive(Debug)]
pub struct Asked {
    question: Body,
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
    shelves: Vec<Shelf>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shelf {
    heading: Heading,
    quotes: Vec<Uuid>,
}

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq)]
pub struct Heading(Text);

#[derive(derive_more::Display, Clone, Copy, Debug)]
#[display("unfiled")]
struct Unfiled;

#[derive(derive_more::Display, Debug)]
#[display("  {_0}")]
struct Cited(Text);

#[derive(derive_more::Display, Debug)]
#[display("{titled}\n{lines}")]
struct Section<'shelf> {
    titled: &'shelf Heading,
    lines: Text,
}

#[derive(derive_more::Display, Debug)]
#[display(
    "Earlier owner words bearing on this, by level, then by ruling; each is its message's short uuid, the day it was \
     said and the words verbatim:\n{_0}"
)]
struct Shelved(Text);

#[derive(Debug)]
pub struct Parts {
    pub kept: BTreeSet<Uuid>,
    pub unread: Unread,
}

#[derive(Ours, serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
enum Loss {
    Unrun,
    Malformed,
    Errored,
    Unsucceeded,
    Unlisted,
}

#[derive(Measure, Ours, serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(transparent)]
pub struct Unread(BTreeMap<Loss, Count>);

impl Asked {
    pub fn new(said: &Body) -> Asked {
        Asked { question: said.clone() }
    }

    pub fn reading(&self, history: &[Said], scratch: &Place) -> Reading {
        let shards = Prompt::calls(&self.said(history)).ignoring(Ignored::Unlimited).unwrap_or_default();
        let chunks = Count::shared(Count::of(history), shards).chunked(history);
        let asked = |at: Location| {
            let prompted =
                |chunk: &Vec<Said>| Prompt { said: self.said(chunk), model: Model::Haiku, directory: at.clone() };
            chunks.iter().map(prompted).collect()
        };
        let prompts = scratch.at(asked);
        Reading { chunks, prompts }
    }

    fn said(&self, history: &[Said]) -> Text {
        Text::told(&Stopped { said: &self.question, asking: Task::Selecting.over(history) })
    }
}

impl Reading {
    pub fn prompts(&self) -> &[Prompt] {
        &self.prompts
    }

    pub fn quoted(&self, heard: &[Option<Reply>]) -> Vec<Option<Vec<Quote>>> {
        self.chunks.iter().zip(heard).map(|(chunk, read)| Answers::quoted(read.as_ref()?, chunk)).collect()
    }
}

impl From<Unanswered<Unreplied>> for Loss {
    fn from(unanswered: Unanswered<Unreplied>) -> Loss {
        match unanswered {
            Unanswered::Unrun => Loss::Unrun,
            Unanswered::Unheard(Unreplied::Malformed(_malformed)) => Loss::Malformed,
            Unanswered::Unheard(Unreplied::Errored) => Loss::Errored,
            Unanswered::Unheard(Unreplied::Unsucceeded) => Loss::Unsucceeded,
        }
    }
}

impl Unread {
    pub fn of<T>(heard: Vec<Result<Reply, Unanswered<Unreplied>>>, read: &[Option<T>]) -> Unread {
        Unread::total(heard.into_iter().zip(read).map(|(reply, listed)| Unread::heard(reply, listed.as_ref())))
    }

    pub fn heard<T>(reply: Result<Reply, Unanswered<Unreplied>>, listed: Option<&T>) -> Unread {
        let lost = match (reply, listed) {
            (Ok(_reply), Some(_listed)) => None,
            (Ok(_reply), None) => Some(Loss::Unlisted),
            (Err(unanswered), _listed) => Some(Loss::from(unanswered)),
        };
        Unread(Count::grouped(lost))
    }

    pub fn missed(&self) -> Option<Missed> {
        let missed = Count::total(self.0.values().copied());
        (missed != Count::default()).then(|| Missed::new(missed))
    }
}

impl Answers {
    pub fn quoted(reply: &Reply, candidates: &[Said]) -> Option<Vec<Quote>> {
        let picked: Vec<Picked> = reply.listed().ignoring(Ignored::Unpicked)?;
        let quoted =
            picked.iter().filter_map(|pick| candidates.iter().find_map(|said| said.quoted(&pick.uuid, &pick.quote)));
        Some(quoted.collect())
    }

    pub fn found(quotes: Vec<Quote>, unread: Unread) -> Answers {
        Answers { quotes, unread, shelves: Vec::new() }
    }

    pub fn none() -> Answers {
        Answers::found(Vec::new(), Unread::default())
    }

    pub fn parts(self) -> Parts {
        let kept = self.quotes.iter().map(|quote| quote.made(|uuid, _at| uuid.clone())).collect();
        Parts { kept, unread: self.unread }
    }

    pub fn judge(&self, message: &Body, scratch: &Place) -> Option<Prompt> {
        self.quotes.first().map(|_first| {
            let excerpts = self.quotes.iter().collect::<Encoded>().shown(Joint::Lines);
            let said = Text::told(&Stopped { said: message, asking: Asking::judging(Text::told(&excerpts)) });
            scratch.at(|directory| Prompt { said, model: Model::Opus, directory })
        })
    }

    pub fn bearing(&self, reply: &Reply) -> Option<Count> {
        self.bearers(reply).map(Count::of)
    }

    pub fn bearers(&self, reply: &Reply) -> Option<BTreeSet<Uuid>> {
        let named: Vec<Uuid> = reply.listed().ignoring(Ignored::Unpicked)?;
        let shown: BTreeSet<Uuid> = self.quotes.iter().map(|quote| quote.made(|uuid, _at| uuid.clone())).collect();
        Some(named.into_iter().filter(|uuid| shown.contains(uuid)).collect())
    }

    #[must_use]
    pub fn shelved(self, shelves: Vec<Shelf>) -> Answers {
        Answers { shelves, ..self }
    }

    pub fn shown(self) -> Option<Shown> {
        self.quotes.first()?;
        let placed = || Ordinal::every().zip(&self.shelves);
        let home = |quote: &Quote| {
            quote.made(|uuid, _when| placed().find(|(_at, shelf)| shelf.quotes.contains(uuid)).map(|(at, _shelf)| at))
        };
        let section = |at: Option<Ordinal>, titled: &Heading| {
            let lines = self.quotes.iter().filter(|quote| home(quote) == at);
            let cited: Vec<Cited> = lines.map(|quote| Cited(Text::told(&quote.cited()))).collect();
            cited.first().map(|_first| Text::told(&Section { titled, lines: Joint::Lines.joining(&cited) }))
        };
        let shelved = placed().filter_map(|(at, shelf)| section(Some(at), &shelf.heading));
        let unfiled = section(None, &Heading::new(Text::told(&Unfiled)));
        Some(Shown::said(Shelved(Joint::Run.joining(shelved.chain(unfiled)))))
    }
}

impl Shelf {
    pub fn new(heading: Heading, quotes: Vec<Uuid>) -> Shelf {
        Shelf { heading, quotes }
    }
}
