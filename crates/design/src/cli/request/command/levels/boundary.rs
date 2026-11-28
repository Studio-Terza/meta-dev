use std::collections::BTreeMap;
use std::fmt;

use design_messages::{Numbered, Said};
use strum::VariantArray;
use transcript_ports::{Body, Uuid};

use super::super::crew::{Prompt, Reply};
use super::super::hook::answers::Replied;

#[derive(
    serde::Deserialize,
    serde::Serialize,
    strum::Display,
    VariantArray,
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case")]
pub enum Level {
    Ideal,
    #[serde(rename = "high-level")]
    #[strum(serialize = "high-level")]
    High,
    Feature,
    Impl,
}

#[derive(serde::Deserialize, serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Labelled {
    uuid: Uuid,
    level: Option<Level>,
    parent: Option<Uuid>,
}

#[derive(serde::Deserialize, Debug)]
struct Mark {
    n: usize,
    level: Level,
    parent: Option<usize>,
}

#[derive(Debug)]
pub struct Labelling<'history> {
    history: &'history [Said],
    prompts: Vec<Prompt>,
}

#[derive(Debug)]
struct Window<'history> {
    history: &'history [Said],
    first: usize,
    last: usize,
}

#[derive(Debug)]
struct Levels;

#[derive(Debug)]
pub struct Placing<'said> {
    said: &'said Body,
}

#[derive(serde::Deserialize, Debug)]
struct Placed {
    level: Level,
}

impl Level {
    pub fn at(depth: usize) -> Level {
        Level::VARIANTS.get(depth).copied().unwrap_or(Level::Impl)
    }

    pub fn placed(reply: &Reply) -> Option<Level> {
        Replied::from(reply).single::<Placed>().map(|placed| placed.level)
    }
}

impl Labelled {
    pub fn uuid(&self) -> &Uuid {
        &self.uuid
    }

    pub fn level(&self) -> Option<Level> {
        self.level
    }

    pub fn parent(&self) -> Option<&Uuid> {
        self.parent.as_ref()
    }
}

impl<'history> Labelling<'history> {
    const WINDOW: usize = 200;

    pub fn new(history: &'history [Said]) -> Labelling<'history> {
        let prompts = (1..=history.len())
            .step_by(Labelling::WINDOW)
            .map(|first| {
                let last = first.saturating_add(Labelling::WINDOW - 1).min(history.len());
                Prompt::from(&Window { history, first, last })
            })
            .collect();
        Labelling { history, prompts }
    }

    pub fn prompts(&self) -> &[Prompt] {
        &self.prompts
    }

    pub fn labelled(&self, replies: &[Option<Reply>]) -> Vec<Labelled> {
        let marks: BTreeMap<usize, Mark> = replies
            .iter()
            .zip((1_usize..).step_by(Labelling::WINDOW))
            .flat_map(|(reply, first)| {
                let window = first..first.saturating_add(Labelling::WINDOW);
                let listed: Vec<Mark> = reply.as_ref().map_or_default(|said| Replied::from(said).listed());
                listed.into_iter().filter(move |mark| window.contains(&mark.n))
            })
            .map(|mark| (mark.n, mark))
            .collect();
        let uuids: Vec<&Uuid> = self.history.iter().map(AsRef::as_ref).collect();
        self.history
            .iter()
            .zip(1_usize..)
            .map(|(said, number)| {
                let mark = marks.get(&number);
                let earlier = mark.and_then(|marked| marked.parent).filter(|parent| (1..number).contains(parent));
                Labelled {
                    uuid: AsRef::<Uuid>::as_ref(said).clone(),
                    level: mark.map(|marked| marked.level),
                    parent: earlier.and_then(|parent| uuids.get(parent - 1)).map(|uuid| (*uuid).clone()),
                }
            })
            .collect()
    }
}

impl<'said> Placing<'said> {
    pub fn new(said: &'said Body) -> Placing<'said> {
        Placing { said }
    }
}

impl fmt::Display for Window<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(
            "Below is every message the owner of a software studio wrote to their AI agents, in time order, each headed by its number in brackets. A message headed (replying to the lead's \"...\") answers that question.\n\n",
        )?;
        self.history
            .iter()
            .zip(1..)
            .try_for_each(|(said, number)| write!(formatter, "{}\n\n", Numbered::new(number, said)))?;
        write!(
            formatter,
            "\n{}\
             Each message's parent is the one earlier message whose idea most directly contains it: the child is a strict subset of its parent, such as a narrower case of it, a part or step of it, or a reply that applies it. A parent sits at a higher level than its child. A message with no earlier message containing it has no parent; an ideal usually has none.\n\n\
             Label every message numbered {} to {}, and only those. Reply with JSON only, no prose and no code fence: a list with one entry per message, {{\"n\": its number, \"level\": one of \"ideal\", \"high-level\", \"feature\", \"impl\", \"parent\": the number of its parent, an earlier message, or null}}.",
            Levels, self.first, self.last
        )
    }
}

impl fmt::Display for Levels {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(
            "The owner's ideas nest as a tree of levels of abstraction, and each message sits at one level:\n\
             - ideal: a broadly applicable, near-immutable principle, value or standing rule that binds all later work of its kind, such as how to treat checks, prose, tests, review, approval, agents or the owner's time, or a lasting personal goal;\n\
             - high-level: a plan, project or consideration that serves an ideal and spans many features;\n\
             - feature: one feature, design, spec detail or decision inside a plan;\n\
             - impl: an implementation detail, an instruction about one pull request, file, command, bug or booking, or a short reply to one question.\n\n",
        )
    }
}

impl fmt::Display for Placing<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "An AI agent wrote this message to its owner:\n{}\n\n\
             {}\
             At which level is the work this message is about? Reply with JSON only, no prose and no code fence: {{\"level\": one of \"ideal\", \"high-level\", \"feature\", \"impl\"}}.",
            self.said, Levels
        )
    }
}
