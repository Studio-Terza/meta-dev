use std::num::NonZeroU32;

use file_ports::Location;
use gh_ports::{CheckName, Viewed};
use json_derive::Ours;
use newtype_derive::{Deserialize, Display, Newtype, Serialize};

use super::cited::{Detail, DetailNumber, MessageRef, Project};
use super::place::Given;

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Spec {
    project: Project,
    about: Prose,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    said: Vec<Said>,
    #[serde(rename = "detail")]
    details: Vec<Entry>,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
#[serde(try_from = "Spelled")]
pub(crate) struct Entry {
    id: DetailNumber,
    title: Heading,
    status: Status,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    after: Vec<DetailNumber>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    said: Vec<Said>,
    #[serde(flatten)]
    kind: Kind,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    record: Vec<Prose>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    question: Option<Question>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Spelled {
    id: DetailNumber,
    title: Heading,
    status: Status,
    #[serde(default)]
    after: Vec<DetailNumber>,
    #[serde(default)]
    said: Vec<Said>,
    #[serde(default)]
    feature: Option<Feature>,
    #[serde(default)]
    thesis: Option<Thesis>,
    #[serde(default)]
    record: Vec<Prose>,
    #[serde(default)]
    question: Option<Question>,
}

#[derive(Clone, Copy, Debug, thiserror::Error)]
#[error("a detail is one of a feature or a thesis")]
pub(crate) struct Unkinded;

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Kind {
    Feature(Feature),
    Thesis(Thesis),
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Feature {
    tier: Tier,
    text: Prose,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Thesis {
    flaw: Prose,
    evidence: Vec<Prose>,
    refactor: Prose,
    bars: Vec<Bar>,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Bar {
    Passes {
        check: CheckName,
    },
    NetLines {
        under: Vec<Given>,
        #[serde(rename = "at-most")]
        at_most: Delta,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ruled: Option<MessageRef>,
    },
    Judged {
        bar: Prose,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ruled: Option<MessageRef>,
    },
}

#[derive(Newtype, Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Delta(i64);

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Missed {
    Unpassed {
        detail: Detail,
        check: CheckName,
    },
    NetLines {
        detail: Detail,
        measured: Delta,
        #[serde(rename = "at-most")]
        at_most: Delta,
    },
    Unjudged {
        detail: Detail,
    },
}

#[derive(serde::Deserialize, serde::Serialize, Ours, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Tier {
    Core,
    Secondary,
}

#[derive(serde::Deserialize, serde::Serialize, Ours, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Status {
    Open,
    Deferred,
    Done,
    Dropped,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Said {
    by: Speaker,
    at: MessageRef,
    words: Prose,
}

#[derive(serde::Deserialize, serde::Serialize, Ours, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Speaker {
    Owner,
    Lead,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Question {
    from: Asker,
    asked: Prose,
    options: Vec<Prose>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recommends: Option<Choice>,
}

#[derive(serde::Deserialize, serde::Serialize, Ours, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Asker {
    Work,
    Lead,
}

#[derive(Newtype, Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Choice(NonZeroU32);

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Prose(String);

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Heading(String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lane {
    Core,
    Thesis,
    Secondary,
}

impl Spec {
    pub fn of(&self, detail: &Detail) -> Option<&Spec> {
        detail.made(|project, _number| Some(self).filter(|spec| spec.project == *project))
    }

    pub fn entry(&self, detail: &Detail) -> Option<&Entry> {
        let ours = self.of(detail).is_some();
        detail.made(|_project, number| self.details.iter().find(|entry| ours && entry.id == number))
    }

    fn finished(&self, id: DetailNumber) -> Option<&Entry> {
        self.details.iter().find(|entry| entry.id == id && entry.status != Status::Open)
    }
}

impl TryFrom<Spelled> for Entry {
    type Error = Unkinded;

    fn try_from(spelled: Spelled) -> Result<Entry, Unkinded> {
        let Spelled { id, title, status, after, said, feature, thesis, record, question } = spelled;
        let kind = match (feature, thesis) {
            (Some(built), None) => Ok(Kind::Feature(built)),
            (None, Some(argued)) => Ok(Kind::Thesis(argued)),
            (Some(_), Some(_)) | (None, None) => Err(Unkinded),
        }?;
        Ok(Entry { id, title, status, after, said, kind, record, question })
    }
}

impl Entry {
    pub fn made<'held, Held>(&'held self, built: impl FnOnce(&'held Heading, Status) -> Held) -> Held {
        built(&self.title, self.status)
    }

    pub fn lane(&self) -> Lane {
        match &self.kind {
            Kind::Feature(Feature { tier: Tier::Core, .. }) => Lane::Core,
            Kind::Feature(Feature { tier: Tier::Secondary, .. }) => Lane::Secondary,
            Kind::Thesis(_) => Lane::Thesis,
        }
    }

    pub fn open(&self) -> Option<&Entry> {
        Some(self).filter(|entry| entry.status == Status::Open)
    }

    pub fn ready<'spec>(&'spec self, spec: &'spec Spec) -> Option<&'spec Entry> {
        self.open().filter(|open| open.after.iter().all(|before| spec.finished(*before).is_some()))
    }

    pub fn missed(&self, detail: &Detail, viewed: &Viewed, passed: &[CheckName]) -> Vec<Missed> {
        let bars = match &self.kind {
            Kind::Thesis(thesis) => thesis.bars.as_slice(),
            Kind::Feature(_) => &[],
        };
        bars.iter().filter_map(|bar| bar.missed(detail, viewed, passed)).collect()
    }
}

impl Bar {
    fn missed(&self, cited: &Detail, viewed: &Viewed, passed: &[CheckName]) -> Option<Missed> {
        let detail = cited.clone();
        match self {
            Bar::Passes { check } => {
                (!passed.contains(check)).then(|| Missed::Unpassed { detail, check: check.clone() })
            }
            Bar::NetLines { ruled: Some(_ruling), .. } | Bar::Judged { ruled: Some(_ruling), .. } => None,
            Bar::NetLines { under, at_most, ruled: None } => {
                let within = |path: &str| under.iter().find(|given| given.holds(&Location::from(path)).is_some());
                let measured = Delta(viewed.net(within));
                (measured > *at_most).then_some(Missed::NetLines { detail, measured, at_most: *at_most })
            }
            Bar::Judged { ruled: None, .. } => Some(Missed::Unjudged { detail }),
        }
    }
}

impl Missed {
    #[must_use]
    pub fn unpassed(&self) -> Option<&CheckName> {
        match self {
            Missed::Unpassed { check, .. } => Some(check),
            Missed::NetLines { .. } | Missed::Unjudged { .. } => None,
        }
    }
}

impl Lane {
    #[must_use]
    pub fn turn(last: Option<Lane>, ready: &[Lane]) -> Option<Lane> {
        let core = ready.contains(&Lane::Core);
        let thesis = ready.contains(&Lane::Thesis);
        match (last, core, thesis) {
            (Some(Lane::Core), _, true) | (_, false, true) => Some(Lane::Thesis),
            (_, true, _) => Some(Lane::Core),
            (_, false, false) => ready.contains(&Lane::Secondary).then_some(Lane::Secondary),
        }
    }
}
