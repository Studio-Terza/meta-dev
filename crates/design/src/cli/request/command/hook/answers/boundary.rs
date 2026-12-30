use std::{fmt, iter};

use design_messages::{Messages, Quote, Said};
use json_derive::{Foreign, Ours, Shaped};
use json_ports::Json;
use machine::Fanned;
use newtype::Count;
use pipeline::Measure;
use transcript_ports::{Body, Uuid};

use claude_ports::{Model, Prompt, Unreplied};
use console_ports::Shown;
use digest_ports::Digested;
use dispatch_ports::Unanswered;

use super::super::plot::Plot;
use super::super::tree::{Label, Level};
use crate::cli::Permille;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use invariants::Ignoring;

#[derive(Clone, Debug)]
pub struct Asked {
    question: Shown,
}

#[derive(Debug)]
struct Posed<'asked> {
    asked: &'asked Asked,
    history: &'asked [Said],
}

#[derive(Debug)]
pub struct Reading {
    asked: Asked,
    chunks: Vec<Vec<Said>>,
    plot: Plot,
}

#[derive(Foreign, Shaped, serde::Deserialize, Clone, Debug)]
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
    level: Level,
    label: Label,
    quotes: Messages,
}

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

pipeline::measured! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Scored {
        cases: Count,
        injected: Count,
        bearing: Count,
        gold: Count,
        kept: Count,
        unread: Unread,
    }
}

#[derive(Ours, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Record {
    search: Digested,
    cases: Count,
    injected: Count,
    bearing: Count,
    gold: Count,
    kept: Count,
    unread: Unread,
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

    pub fn new(said: &impl fmt::Display) -> Asked {
        Asked { question: Shown::said(said) }
    }

    pub fn reading(&self, history: &[Said], plot: &Plot) -> Reading {
        let posed = Posed { asked: self, history }.to_string();
        let shards = posed.len().div_ceil(Reading::FITS).max(1);
        let size = history.len().div_ceil(shards).max(1);
        let chunks = history.chunks(size).map(<[Said]>::to_vec).collect();
        Reading { asked: self.clone(), chunks, plot: plot.clone() }
    }
}

impl fmt::Display for Posed<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let written = Json::Compact.written(&self.history).ignoring(Ignored::Unencoded);
        let json = written.map_or_default(|text| text.to_string());
        write!(formatter, "{}\n\n{}\n\n{json}", self.asked, Asked::SELECTING)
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

    pub fn fanned(&self) -> Option<Fanned<Prompt<Picked>>> {
        let posed = self.chunks.iter().map(|chunk| Posed { asked: &self.asked, history: chunk });
        let prompts = posed.map(|asking| self.plot.prompt(&asking, Model::Haiku));
        self.chunks.first().map(|_first| Fanned::new(prompts.collect()))
    }

    pub fn quoted(&self, heard: Vec<Result<Vec<Picked>, Unanswered<Unreplied>>>) -> Answers {
        let unread = Unread::total(heard.iter().map(Unread::heard));
        let quoted = self.chunks.iter().zip(heard).flat_map(|(chunk, reply)| {
            let picked = reply.ignoring(Ignored::Unreplied).into_iter().flatten();
            picked.filter_map(|pick| chunk.iter().find_map(|said| said.quoted(&pick.uuid, &pick.quote)))
        });
        Answers::found(quoted.collect(), unread)
    }
}

impl Unread {
    pub fn heard<Item>(reply: &Result<Vec<Item>, Unanswered<Unreplied>>) -> Unread {
        let one = Count::ONE;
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
}

impl fmt::Display for Unread {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        Count::total([self.unrun, self.malformed, self.errored, self.unsucceeded, self.unlisted]).fmt(formatter)
    }
}

impl Scored {
    pub fn recorded(self, search: Digested) -> Record {
        let Scored { cases, injected, bearing, gold, kept, unread } = self;
        Record { search, cases, injected, bearing, gold, kept, unread }
    }
}

impl Record {
    pub fn checked(self, current: Digested) -> Result<Shown, Failure> {
        match (self.search == current, self.unread == Unread::default()) {
            (true, true) => Ok(self.measures()),
            (true, false) => Err(Failure::Unread(self.unread)),
            (false, _) => Err(Failure::Stale { recorded: self.search, current }),
        }
    }

    fn measures(&self) -> Shown {
        let precision = Permille::of(self.bearing, self.injected);
        let kept = Permille::of(self.kept, self.gold);
        Shown::said(format!(
            "judged precision {precision} per mille: {} of {} passages shown over {} stops bear on their stop; \
             kept recall {kept} per mille of the old hook's {} injected passages, heuristic evidence only\n",
            self.bearing, self.injected, self.cases, self.gold
        ))
    }
}

impl Answers {
    pub fn found(quotes: Vec<Quote>, unread: Unread) -> Answers {
        Answers { quotes, unread, shelves: Vec::new() }
    }

    pub fn none() -> Answers {
        Answers::found(Vec::new(), Unread::default())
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

    pub fn scored(&self, gold: &Messages, bearing: &Messages, judging: Unread) -> Scored {
        let shown = Messages::quoted(&self.quotes);
        Scored {
            cases: Count::ONE,
            injected: shown.count(),
            bearing: bearing.shared(&shown).count(),
            gold: gold.count(),
            kept: gold.shared(&shown).count(),
            unread: self.unread.joined(judging),
        }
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
        let home = |quote: &Quote| self.shelves.iter().position(|shelf| shelf.quotes.quoting(quote).is_some());
        let section = |at: Option<usize>, titled: Shown| {
            let lines = self.quotes.iter().filter(|quote| home(quote) == at);
            let shown = lines.map(|quote| format!("  {}\n", quote.cited())).collect::<Vec<String>>().concat();
            shown.chars().next().map(|_first| format!("{titled}\n{shown}"))
        };
        let shelved = self.shelves.iter().enumerate().filter_map(|(at, shelf)| section(Some(at), Shown::said(shelf)));
        let unfiled = section(None, Shown::said(Answers::UNFILED));
        let shown = iter::once(heading).chain(shelved).chain(unfiled).collect::<Vec<String>>().concat();
        Some(Shown::said(shown))
    }
}

impl fmt::Display for Shelf {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.level, self.label)
    }
}

impl Shelf {
    pub fn new(level: Level, label: Label, quotes: Messages) -> Shelf {
        Shelf { level, label, quotes }
    }

    pub fn among(shelves: &[Shelf], history: &[Said], fresh: &[Said]) -> Vec<Said> {
        let filed: Messages = shelves.iter().map(|shelf| shelf.quotes.clone()).collect();
        let mut read: Vec<Said> = filed.among(history).into_iter().chain(filed.beyond(fresh)).collect();
        read.sort();
        read
    }
}
