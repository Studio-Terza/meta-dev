use std::collections::BTreeSet;

use design_messages::{Quote, Said};
use json_ports::{Decode, Encode, Json};
use newtype::{Newtype, Ours, Serialize, Wrapping};
use transcript_ports::{Body, Uuid};

use claude_ports::{Model, Prompt, Reply};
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

#[derive(Clone, Copy, Debug, strum::IntoStaticStr)]
enum Task {
    #[strum(
        serialize = "Below is a JSON list of earlier messages from the owner, each with its number n, its uuid, its \
                     timestamp, its body and, when it replied to the lead, the lead's message it answered.\nList \
                     every message that bears on the message above: an earlier answer to anything it asks, a \
                     decision, rule, preference or instruction it should follow, or the next step the owner set. A \
                     missed message costs far more than an extra one, so when unsure, include it.\nReply with JSON \
                     only, no prose and no code fence: a list of the numbers n of those messages, such as [12, 3]. \
                     Reply [] if none bear on it."
    )]
    Selecting,
    #[strum(
        serialize = "Below is a JSON list of numbered passages the owner wrote earlier, each with its message uuid, \
                     its timestamp, its excerpt and, when it replied to the lead, the lead's message it answered.\n\
                     Drop only the passages that clearly do not bear on the message above, and keep every passage \
                     that might: an earlier answer to what it asks, or a decision, rule, preference or next step \
                     that bears on what it says it will do. A dropped passage that bore on it costs far more than a \
                     kept one that did not, so when unsure, keep it. List the kept passages most bearing first.\n\
                     Reply with JSON only, no prose and no code fence: a list of passage numbers, such as [3, 1]. \
                     Reply [] if none bear on it."
    )]
    Trimming,
}

impl Task {
    fn model(self) -> Model {
        match self {
            Task::Selecting => Model::Haiku,
            Task::Trimming => Model::Sonnet,
        }
    }
}

#[derive(Ours, Debug, serde::Serialize)]
struct Passage {
    number: Number,
    quote: Quote,
}

#[derive(Newtype, Serialize, Clone, Copy, Debug)]
struct Number(usize);

#[derive(Ours, Debug, serde::Serialize)]
struct Entry {
    n: Number,
    #[serde(flatten)]
    said: Said,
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
    pub fn new(said: &Body, moment: Moment) -> Asked {
        Asked { question: said.clone(), moment }
    }

    pub fn reading(&self, history: &[Said], scratch: &Place) -> Reading {
        let chunks: Vec<Vec<Said>> = history.chunks(Reading::CHUNK).map(<[Said]>::to_vec).collect();
        let prompts = chunks
            .iter()
            .map(|chunk| {
                let entries = chunk.iter().zip(1..).map(|(said, n)| Entry { n: Number(n), said: said.clone() });
                self.prompt(Task::Selecting, &entries.collect::<Vec<Entry>>(), scratch)
            })
            .collect();
        Reading { chunks, prompts }
    }

    pub fn trimming(&self, quotes: &[Quote], scratch: &Place) -> Prompt {
        let numbered =
            quotes.iter().zip(1..).map(|(quote, number)| Passage { number: Number(number), quote: quote.clone() });
        self.prompt(Task::Trimming, &numbered.collect::<Vec<Passage>>(), scratch)
    }

    fn prompt(&self, task: Task, listed: &impl Encode, scratch: &Place) -> Prompt {
        let json = Json::Compact.written(listed).ignoring(Ignored::Unencoded).unwrap_or_default();
        let (moment, asked): (&'static str, &'static str) = (self.moment.into(), task.into());
        let said = format!("{moment}\n{}\n\n{asked}\n\n{json}", self.question);
        Prompt::new(&said, task.model(), scratch.inner())
    }
}

impl Reading {
    const CHUNK: usize = 750;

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

    #[must_use]
    pub fn and<T>(self, also: &[Option<T>]) -> Unread {
        let more = Unread::of(also);
        let add = |left: Count, right: Count| Count::new(left.into_inner() + right.into_inner());
        Unread { failed: add(self.failed, more.failed), asked: add(self.asked, more.asked) }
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
        let start = letters.iter().rposition(|letter| *letter == Self::OPEN).unwrap_or(letters.len());
        let end = letters.iter().rposition(|letter| *letter == Self::CLOSE).map_or(start, |last| last + 1);
        Shown::said(letters.get(start..end).unwrap_or_default().iter().collect::<String>())
    }
}

impl Answers {
    pub fn kept(reply: &Reply, quotes: &[Quote]) -> Option<Vec<Quote>> {
        let mut named: BTreeSet<usize> = BTreeSet::new();
        let listed = Replied(reply).listed::<usize>()?;
        let kept = listed
            .into_iter()
            .filter(|number| named.insert(*number))
            .filter_map(|number| quotes.get(number.checked_sub(1)?).cloned());
        Some(kept.collect())
    }

    pub fn quoted(reply: &Reply, candidates: &[Said]) -> Option<Vec<Quote>> {
        let picked: BTreeSet<usize> = Replied(reply).listed::<usize>()?.into_iter().collect();
        Some(picked.iter().filter_map(|n| candidates.get(n.checked_sub(1)?)).filter_map(Said::opening).collect())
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
        let Unread { failed, asked } = self.unread;
        let missing = (failed.into_inner() > 0).then(|| {
            format!(
                "The search for earlier owner words could not read {failed} of its {asked} model replies, so words \
                 bearing on this may be missing.\n"
            )
        });
        let heading = self.quotes.first().map(|_first| format!("{}\n", Answers::HEADING));
        let opened = missing.iter().chain(&heading).cloned().reduce(|left, right| format!("{left}{right}"))?;
        let lines = self.quotes.iter().filter_map(|quote| Json::Compact.written(quote).ignoring(Ignored::Unencoded));
        Some(Shown::said(lines.fold(opened, |shown, line| format!("{shown}{line}\n"))))
    }
}

impl Unread {
    pub fn failed(self) -> Count {
        self.failed
    }
}
