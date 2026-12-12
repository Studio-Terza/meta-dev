use std::collections::BTreeSet;
use std::iter;

use design_messages::{Quote, Said};
use file_ports::Location;
use json_ports::{Decode, Json};
use newtype::{Display, Newtype, Ours};
use pipeline::Measure;
use transcript_ports::{Body, Uuid};

use claude_ports::{Model, Prompt, Reply, Unreplied};
use console_ports::Shown;
use dispatch_ports::Unanswered;

use crate::cli::request::Place;
use crate::cli::request::ignored::Ignored;
use crate::cli::{Count, Missed};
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
    shelves: Vec<Shelf>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shelf {
    heading: Heading,
    quotes: Vec<Uuid>,
}

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq)]
pub struct Heading(String);

#[derive(Debug)]
pub struct Parts {
    pub kept: BTreeSet<Uuid>,
    pub unread: Unread,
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
        let asked = |at: Location| {
            chunks.iter().map(|chunk| Prompt::new(&self.said(chunk).read(), Model::Haiku, &at)).collect()
        };
        let prompts = scratch.at(asked);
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
    pub fn of<T>(heard: Vec<Result<Reply, Unanswered<Unreplied>>>, read: &[Option<T>]) -> Unread {
        Unread::total(heard.into_iter().zip(read).map(|(reply, listed)| Unread::heard(reply, listed.as_ref())))
    }

    pub fn heard<T>(reply: Result<Reply, Unanswered<Unreplied>>, listed: Option<&T>) -> Unread {
        let one = Count::new(1);
        match (reply, listed) {
            (Ok(_reply), Some(_listed)) => Unread::default(),
            (Ok(_reply), None) => Unread { unlisted: one, ..Unread::default() },
            (Err(Unanswered::Unrun), _listed) => Unread { unrun: one, ..Unread::default() },
            (Err(Unanswered::Unheard(Unreplied::Malformed(_malformed))), _listed) => {
                Unread { malformed: one, ..Unread::default() }
            }
            (Err(Unanswered::Unheard(Unreplied::Errored)), _listed) => Unread { errored: one, ..Unread::default() },
            (Err(Unanswered::Unheard(Unreplied::Unsucceeded)), _listed) => {
                Unread { unsucceeded: one, ..Unread::default() }
            }
        }
    }

    pub fn whole(&self) -> Option<&Unread> {
        Some(self).filter(|unread| unread.summed() == Count::new(0))
    }

    pub fn missed(&self) -> Option<Missed> {
        self.whole().map_or_else(|| Some(Missed::new(self.summed())), |_whole| None)
    }

    fn summed(&self) -> Count {
        Count::total([self.unrun, self.malformed, self.errored, self.unsucceeded, self.unlisted])
    }
}

impl Replied<'_> {
    const OPEN: char = '[';
    const CLOSE: char = ']';

    pub fn new(reply: &Reply) -> Replied<'_> {
        Replied(reply)
    }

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
        Answers { quotes, unread, shelves: Vec::new() }
    }

    pub fn none() -> Answers {
        Answers::found(Vec::new(), Unread::default())
    }

    pub fn parts(self) -> Parts {
        let kept = self.quotes.iter().map(|quote| quote.made(|uuid, _at| uuid.clone())).collect();
        Parts { kept, unread: self.unread }
    }
}

impl Answers {
    const JUDGING: &'static str = "Below, as JSON lines, are excerpts of the owner's earlier messages that a search \
                                   showed the agent beside its message.\nJudge each excerpt on its own: does it \
                                   bear on the message, as an earlier answer to anything it asks, a decision, rule, \
                                   preference or instruction it should follow, or the next step the owner set?\nReply \
                                   with JSON only, no prose and no code fence: the list of the uuids of the excerpts \
                                   that bear on it, such as [\"uuid\"]. Reply [] if none do.";

    pub fn judge(&self, said: &Body, scratch: &Place) -> Option<Prompt> {
        let lines = self.quotes.iter().filter_map(|quote| Json::Compact.written(quote).ignoring(Ignored::Unencoded));
        let excerpts = lines.map(|line| format!("{line}\n")).collect::<Vec<String>>().concat();
        let moment: &'static str = Moment::Stopping.into();
        let asked = format!("{moment}\n{said}\n\n{}\n\n{excerpts}", Answers::JUDGING);
        self.quotes.first().map(|_first| scratch.at(|at| Prompt::new(&asked, Model::Opus, &at)))
    }

    pub fn bearing(&self, reply: &Reply) -> Option<Count> {
        self.bearers(reply).map(|bearing| Count::new(bearing.len()))
    }

    pub fn bearers(&self, reply: &Reply) -> Option<BTreeSet<Uuid>> {
        let named: Vec<Uuid> = Replied(reply).listed()?;
        let shown: BTreeSet<Uuid> = self.quotes.iter().map(|quote| quote.made(|uuid, _at| uuid.clone())).collect();
        Some(named.into_iter().filter(|uuid| shown.contains(uuid)).collect())
    }
}

impl Answers {
    const HEADING: &'static str = "Earlier owner words bearing on this, by level, then by ruling; each is its message's short uuid, the day it \
         was said and the words verbatim:";
    const UNFILED: &'static str = "unfiled";

    #[must_use]
    pub fn shelved(self, shelves: Vec<Shelf>) -> Answers {
        Answers { shelves, ..self }
    }

    pub fn shown(self) -> Option<Shown> {
        let heading = self.quotes.first().map(|_first| format!("{}\n", Answers::HEADING))?;
        let home =
            |quote: &Quote| quote.made(|uuid, _at| self.shelves.iter().position(|shelf| shelf.quotes.contains(uuid)));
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
