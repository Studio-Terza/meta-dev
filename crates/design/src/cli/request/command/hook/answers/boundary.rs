use std::collections::BTreeSet;

use design_messages::{Quote, Said};
use json_ports::{Decode, Json};
use newtype::{Display, Newtype, Ours, Wrapping};
use pipeline::Measure;
use transcript_ports::{Body, Uuid};

use claude_ports::{Model, Prompt, Reply, Unreplied};
use console_ports::Shown;
use dispatch_ports::Unanswered;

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

#[derive(Debug, serde::Deserialize)]
struct Pick {
    asks: Option<Body>,
    answered: Vec<Uuid>,
    passages: Vec<Picked>,
}

#[derive(Debug, serde::Deserialize)]
struct Judgement {
    bearing: Vec<Uuid>,
    settling: Vec<Uuid>,
}

#[derive(Clone, Copy, Debug)]
pub struct Judged {
    pub bearing: Count,
    pub answered: Count,
    pub settled: Count,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Verdict {
    #[default]
    Silent,
    Open(Body),
    Answered(Body, BTreeSet<Uuid>),
}

#[derive(Debug, PartialEq)]
pub struct Answers {
    quotes: Vec<Quote>,
    unread: Unread,
    shelves: Vec<Shelf>,
    verdict: Verdict,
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

#[derive(Clone, Copy, Debug)]
enum Bracket {
    List,
    Object,
}

impl Asked {
    const SELECTING: &'static str = "Below is a JSON list of earlier messages from the owner, each with its uuid, \
                                     its timestamp, its body and, when it replied to the lead, the lead's message \
                                     it answered.\nList every passage that bears on the message: an earlier answer \
                                     to anything it asks, a decision, rule, preference or instruction it should \
                                     follow, or the next step the owner set. A missed passage costs far more than \
                                     an extra one, so when unsure, include it.\nAlso say whether the message asks \
                                     its reader a question or for a decision, and which earlier messages already \
                                     settle it: a message settles it when its decision, rule, preference or \
                                     instruction decides the answer, even when it was said before the question and \
                                     does not name it. An unmarked answer makes the owner answer twice, so list \
                                     every message that settles it.\nReply with JSON only, no prose and no code \
                                     fence: one object {\"asks\": the question the message asks, copied exactly, or \
                                     null when it asks nothing, \"answered\": the full uuids of the earlier messages \
                                     that already settle that question, [] when none do, \"passages\": a list of \
                                     {\"uuid\": the full uuid of the message, \"quote\": an excerpt of its body \
                                     copied exactly, character for character, one or two sentences}}. Every \
                                     settling message also has a passage quoting its answer. Reply {\"asks\": null, \
                                     \"answered\": [], \"passages\": []} if it asks nothing and none bear on it.";

    pub fn new(said: &Body, moment: Moment) -> Asked {
        Asked { question: said.clone(), moment }
    }

    pub fn reading(&self, history: &[Said], scratch: &Place) -> Reading {
        let whole = self.said(history);
        let shards = whole.read().len().div_ceil(Reading::FITS).max(1);
        let size = history.len().div_ceil(shards).max(1);
        let chunks: Vec<Vec<Said>> = history.chunks(size).map(<[Said]>::to_vec).collect();
        let prompts =
            chunks.iter().map(|chunk| Prompt::new(&self.said(chunk).read(), Model::Haiku, scratch.inner())).collect();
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

    pub fn read(&self, fanned: Vec<Result<Reply, Unanswered<Unreplied>>>, unread: Unread) -> Answers {
        let heard = fanned.iter().map(|reply| reply.as_ref().ignoring(Ignored::Unreplied));
        let read: Vec<Option<Answers>> =
            self.chunks.iter().zip(heard).map(|(chunk, reply)| Answers::quoted(reply?, chunk)).collect();
        let counted = unread.joined(Unread::of(fanned, &read));
        read.into_iter().flatten().fold(Answers::found(Vec::new(), counted), Answers::joined)
    }
}

impl Verdict {
    fn of(asks: Option<Body>, answered: Vec<Uuid>, quotes: &[Quote]) -> Verdict {
        let settling: BTreeSet<Uuid> = answered
            .into_iter()
            .filter(|uuid| quotes.iter().any(|quote| AsRef::<Uuid>::as_ref(quote) == uuid))
            .collect();
        match (asks, settling.first()) {
            (None, _settling) => Verdict::Silent,
            (Some(question), None) => Verdict::Open(question),
            (Some(question), Some(_first)) => Verdict::Answered(question, settling),
        }
    }

    fn by(&self) -> BTreeSet<Uuid> {
        match self {
            Verdict::Answered(_question, by) => by.clone(),
            Verdict::Silent | Verdict::Open(_) => BTreeSet::new(),
        }
    }

    fn joined(self, other: Verdict) -> Verdict {
        match (self, other) {
            (Verdict::Silent, rest) => rest,
            (Verdict::Answered(question, mut by), Verdict::Answered(_again, more)) => {
                by.extend(more);
                Verdict::Answered(question, by)
            }
            (Verdict::Open(_), answered @ Verdict::Answered(..))
            | (answered @ (Verdict::Answered(..) | Verdict::Open(_)), Verdict::Silent | Verdict::Open(_)) => answered,
        }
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

    pub fn summed(self) -> Count {
        Count::total([self.unrun, self.malformed, self.errored, self.unsucceeded, self.unlisted])
    }
}

impl Replied<'_> {
    const LIST: [char; 2] = ['[', ']'];
    const OBJECT: [char; 2] = ['{', '}'];

    pub fn new(reply: &Reply) -> Replied<'_> {
        Replied(reply)
    }

    pub fn listed<T: Decode>(self) -> Option<Vec<T>> {
        Json::read(self.braced(Bracket::List).read()).ignoring(Ignored::Unpicked)
    }

    fn held<T: Decode>(self) -> Option<T> {
        Json::read(self.braced(Bracket::Object).read()).ignoring(Ignored::Unpicked)
    }

    fn braced(self, bracket: Bracket) -> Shown {
        let [open, close] = match bracket {
            Bracket::List => Self::LIST,
            Bracket::Object => Self::OBJECT,
        };
        let letters: Vec<char> = self.0.as_ref().chars().collect();
        let start = letters.iter().position(|letter| *letter == open).unwrap_or(letters.len());
        let end = letters.iter().rposition(|letter| *letter == close).map_or(start, |last| last + 1);
        Shown::said(letters.get(start..end).unwrap_or_default().iter().collect::<String>())
    }
}

impl Answers {
    fn quoted(reply: &Reply, candidates: &[Said]) -> Option<Answers> {
        let Pick { asks, answered, passages } = Replied(reply).held()?;
        let quotes: Vec<Quote> = passages
            .iter()
            .filter_map(|pick| candidates.iter().find_map(|said| said.quoted(&pick.uuid, &pick.quote)))
            .collect();
        let verdict = Verdict::of(asks, answered, &quotes);
        Some(Answers { verdict, ..Answers::found(quotes, Unread::default()) })
    }

    fn joined(self, other: Answers) -> Answers {
        let Answers { mut quotes, unread, shelves, verdict } = self;
        quotes.extend(other.quotes);
        Answers { quotes, unread: unread.joined(other.unread), shelves, verdict: verdict.joined(other.verdict) }
    }

    pub fn found(quotes: Vec<Quote>, unread: Unread) -> Answers {
        Answers { quotes, unread, shelves: Vec::new(), verdict: Verdict::Silent }
    }

    pub fn none() -> Answers {
        Answers::found(Vec::new(), Unread::default())
    }

    pub fn parts(self) -> Parts {
        Parts { kept: self.quotes.iter().map(AsRef::<Uuid>::as_ref).cloned().collect(), unread: self.unread }
    }
}

impl Answers {
    const JUDGING: &'static str = "Below, as JSON lines, are excerpts of the owner's earlier messages that a search \
                                   showed the agent beside its message.\nJudge each excerpt on its own: does it \
                                   bear on the message, as an earlier answer to anything it asks, a decision, rule, \
                                   preference or instruction it should follow, or the next step the owner set?\nThen, \
                                   if the message asks its reader a question, for a decision or for permission, judge \
                                   which excerpts already settle it: their decision, rule, preference, instruction or \
                                   permission decides the answer, even when said before the question and without \
                                   naming it.\nReply with JSON only, no prose and no code fence: one object \
                                   {\"bearing\": the uuids of the excerpts that bear on it, \"settling\": the uuids \
                                   of the excerpts that settle its question}. Reply {\"bearing\": [], \"settling\": \
                                   []} if none do.";

    pub fn judge(&self, said: &Body, scratch: &Place) -> Option<Prompt> {
        let lines = self.quotes.iter().filter_map(|quote| Json::Compact.written(quote).ignoring(Ignored::Unencoded));
        let excerpts = lines.fold(String::new(), |shown, line| format!("{shown}{line}\n"));
        let moment: &'static str = Moment::Stopping.into();
        let asked = format!("{moment}\n{said}\n\n{}\n\n{excerpts}", Answers::JUDGING);
        self.quotes.first().map(|_first| Prompt::new(&asked, Model::Opus, scratch.inner()))
    }

    pub fn judged(&self, reply: &Reply) -> Option<Judged> {
        let Judgement { bearing, settling } = Replied(reply).held()?;
        let shown: BTreeSet<&Uuid> = self.quotes.iter().map(AsRef::<Uuid>::as_ref).collect();
        let bearers: BTreeSet<&Uuid> = bearing.iter().filter(|uuid| shown.contains(uuid)).collect();
        let by = self.verdict.by();
        Some(Judged {
            bearing: Count::new(bearers.len()),
            answered: Count::new(by.len()),
            settled: Count::new(by.iter().filter(|uuid| settling.contains(uuid)).count()),
        })
    }
}

impl Answers {
    const HEADING: &'static str = "Earlier owner words bearing on this, by level, then by ruling; each is its message's short uuid, the day it \
         was said and the words verbatim:";
    const UNFILED: &'static str = "unfiled";
    const ANSWERED: &'static str = "Already answered:";

    #[must_use]
    pub fn shelved(self, shelves: Vec<Shelf>) -> Answers {
        Answers { shelves, ..self }
    }

    fn answering(&self) -> Shown {
        let by = self.verdict.by();
        let answers = self.quotes.iter().filter(|quote| by.contains(AsRef::<Uuid>::as_ref(*quote)));
        Shown::said(
            answers.fold(String::new(), |shown, quote| format!("{shown}{} {}\n", Answers::ANSWERED, quote.cited())),
        )
    }

    pub fn shown(self) -> Option<Shown> {
        let answering = self.answering();
        let heading = self.quotes.first().map(|_first| format!("{}{}\n", answering.read(), Answers::HEADING))?;
        let home =
            |quote: &Quote| self.shelves.iter().position(|shelf| shelf.quotes.contains(AsRef::<Uuid>::as_ref(quote)));
        let section = |at: Option<usize>, titled: &Heading| {
            let lines = self.quotes.iter().filter(|quote| home(quote) == at);
            let shown = lines.fold(String::new(), |shown, quote| format!("{shown}  {}\n", quote.cited()));
            shown.chars().next().map(|_first| format!("{titled}\n{shown}"))
        };
        let shelved = self.shelves.iter().enumerate().filter_map(|(at, shelf)| section(Some(at), &shelf.heading));
        let unfiled = section(None, &Heading::new(Answers::UNFILED.to_owned()));
        Some(Shown::said(shelved.chain(unfiled).fold(heading, |shown, part| format!("{shown}{part}"))))
    }
}

impl Shelf {
    pub fn new(heading: Heading, quotes: Vec<Uuid>) -> Shelf {
        Shelf { heading, quotes }
    }
}
