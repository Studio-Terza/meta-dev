use std::collections::BTreeSet;
use std::ops::Not;

use design_messages::Quote;
use grammar::rulings::{self, Quoted, Ruled, Rulings};
use json_ports::{Decode, Json};
use newtype::{Checked, CheckedDeserialize, Newtype, Ours, Serialize, Wrapping};
use transcript_ports::{Body, Uuid};

use claude_ports::{Model, Prompt, Reply};
use console_ports::Shown;

use crate::cli::Count;
use crate::cli::request::Place;
use crate::cli::request::ignored::Ignored;
use invariants::Ignoring;

#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::IntoStaticStr)]
pub(crate) enum Moment {
    #[strum(serialize = "An AI agent just ended its turn with this message to its owner:")]
    Stopping,
    #[strum(serialize = "An AI agent is about to send this brief or message to another agent, who will act on it:")]
    Briefing,
}

#[derive(
    Ours,
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    serde::Serialize,
    serde::Deserialize,
    strum::IntoStaticStr,
    strum::VariantArray,
)]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub(crate) enum Level {
    Ideal,
    High,
    Feature,
    Impl,
}

#[derive(Newtype, CheckedDeserialize, Serialize, Clone, Debug, PartialEq, Eq)]
#[newtype(checked)]
pub(crate) struct Label(String);

#[derive(Debug, thiserror::Error)]
#[error("a ruling's label is one line of words")]
pub(crate) struct Unlabelled;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Ruling {
    level: Level,
    label: Label,
    quotes: Vec<Quote>,
}

#[derive(Debug, PartialEq)]
pub struct Answers {
    rulings: Vec<Ruling>,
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
pub struct Replied<'reply> {
    reply: &'reply Reply,
    opened: Opening,
}

#[derive(Clone, Copy, Debug)]
enum Opening {
    Last,
    First,
}

impl Checked for Label {
    type Error = Unlabelled;

    fn checked(text: &String) -> Result<&String, Unlabelled> {
        Ruled::new(rulings::Level::Ideal, text, Vec::new()).map(|_ruled| text).ok_or(Unlabelled)
    }
}

impl Ruling {
    pub(crate) fn new(level: Level, label: Label, quotes: Vec<Quote>) -> Ruling {
        Ruling { level, label, quotes }
    }

    pub(crate) fn level(&self) -> Level {
        self.level
    }

    fn ruled(&self) -> Option<Ruled<'_>> {
        let quoted = self.quotes.iter().filter_map(Quote::quoted).collect::<Vec<Quoted<'_>>>();
        quoted.first()?;
        Ruled::new(self.level.ruled(), self.label.inner(), quoted)
    }
}

impl Level {
    fn ruled(self) -> rulings::Level {
        match self {
            Level::Ideal => rulings::Level::Ideal,
            Level::High => rulings::Level::High,
            Level::Feature => rulings::Level::Feature,
            Level::Impl => rulings::Level::Impl,
        }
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

    pub fn failed(self) -> Count {
        self.failed
    }
}

impl<'reply> Replied<'reply> {
    const OPEN: char = '[';
    const CLOSE: char = ']';

    pub fn new(reply: &'reply Reply) -> Replied<'reply> {
        Replied { reply, opened: Opening::Last }
    }

    #[must_use]
    pub fn nested(self) -> Replied<'reply> {
        Replied { opened: Opening::First, ..self }
    }

    pub fn listed<T: Decode>(self) -> Option<Vec<T>> {
        Json::read(self.braced().read()).ignoring(Ignored::Unpicked)
    }

    fn braced(self) -> Shown {
        let letters: Vec<char> = self.reply.as_ref().chars().collect();
        let opening = |letter: &char| *letter == Self::OPEN;
        let found = match self.opened {
            Opening::Last => letters.iter().rposition(opening),
            Opening::First => letters.iter().position(opening),
        };
        let start = found.unwrap_or(letters.len());
        let end = letters.iter().rposition(|letter| *letter == Self::CLOSE).map_or(start, |last| last + 1);
        Shown::said(letters.get(start..end).unwrap_or_default().iter().collect::<String>())
    }
}

impl Answers {
    const FLAT: &'static str = "picked by the flat search over every owner message";
    const JUDGING: &'static str = "Below, as JSON lines, are excerpts of the owner's earlier messages that a search \
                                   showed the agent beside its message.\nJudge each excerpt on its own: does it \
                                   bear on the message, as an earlier answer to anything it asks, a decision, rule, \
                                   preference or instruction it should follow, or the next step the owner set?\nReply \
                                   with JSON only, no prose and no code fence: the list of the uuids of the excerpts \
                                   that bear on it, such as [\"uuid\"]. Reply [] if none do.";

    pub fn flat(quotes: Vec<Quote>, unread: Unread) -> Answers {
        let label = Label(Answers::FLAT.to_owned());
        let rulings = quotes.is_empty().not().then(|| Ruling::new(Level::Impl, label, quotes));
        Answers { rulings: rulings.into_iter().collect(), unread }
    }

    pub(crate) fn ruled(rulings: Vec<Ruling>, unread: Unread) -> Answers {
        Answers { rulings, unread }
    }

    pub fn none() -> Answers {
        Answers::flat(Vec::new(), Unread::of::<Quote>(&[]))
    }

    pub fn quotes(&self) -> Vec<Quote> {
        let mut seen: BTreeSet<&Uuid> = BTreeSet::new();
        let quoted = self.rulings.iter().flat_map(|ruling| ruling.quotes.iter());
        quoted.filter(|quote| seen.insert(AsRef::<Uuid>::as_ref(*quote))).cloned().collect()
    }

    pub fn judge(&self, said: &Body, scratch: &Place) -> Option<Prompt> {
        let quotes = self.quotes();
        let lines = quotes.iter().filter_map(|quote| Json::Compact.written(quote).ignoring(Ignored::Unencoded));
        let excerpts = lines.fold(String::new(), |shown, line| format!("{shown}{line}\n"));
        let moment: &'static str = Moment::Stopping.into();
        let asked = format!("{moment}\n{said}\n\n{}\n\n{excerpts}", Answers::JUDGING);
        quotes.first().map(|_first| Prompt::new(&asked, Model::Opus, scratch.inner()))
    }

    pub fn bearing(&self, reply: &Reply) -> Option<BTreeSet<Uuid>> {
        let named: Vec<Uuid> = Replied::new(reply).listed()?;
        let shown: BTreeSet<Uuid> = self.quotes().iter().map(AsRef::<Uuid>::as_ref).cloned().collect();
        Some(named.into_iter().filter(|uuid| shown.contains(uuid)).collect())
    }

    pub fn parts(self) -> Parts {
        let quoted = self.rulings.iter().flat_map(|ruling| ruling.quotes.iter());
        Parts { kept: quoted.map(AsRef::<Uuid>::as_ref).cloned().collect(), unread: self.unread }
    }

    pub fn shown(self) -> Option<Shown> {
        let Unread { failed, asked } = self.unread;
        let missing = (failed.into_inner() > 0).then(|| {
            format!(
                "The search for earlier owner words could not read {failed} of its {asked} model replies, so words \
                 bearing on this may be missing.\n"
            )
        });
        let ruled = self.rulings.iter().filter_map(Ruling::ruled).collect::<Vec<Ruled<'_>>>();
        let block = ruled.is_empty().not().then(|| Rulings::new(ruled).to_string());
        missing.into_iter().chain(block).reduce(|left, right| format!("{left}{right}")).map(Shown::said)
    }
}
