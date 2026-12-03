use std::num::NonZeroU32;

use newtype::{Deserialize, Display, Newtype, Ours, Serialize};

use super::cited::{Detail, DetailNumber, MessageRef, Project};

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
    bars: Vec<Prose>,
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
    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn entry(&self, detail: &Detail) -> Option<&Entry> {
        let ours = *detail.project() == self.project;
        self.details.iter().find(|entry| ours && entry.id == detail.number())
    }

    fn finished(&self, id: DetailNumber) -> Option<&Entry> {
        self.details.iter().find(|entry| entry.id == id && entry.status != Status::Open)
    }
}

impl Entry {
    pub fn title(&self) -> &Heading {
        &self.title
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
