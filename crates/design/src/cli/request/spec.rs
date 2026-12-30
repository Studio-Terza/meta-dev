use std::num::NonZeroU32;

use console_ports::Shown;
use file_ports::Location;
use gh_ports::{Check, CheckName};
use json_derive::Ours;
use newtype_derive::{Deserialize, Display, Serialize};

use super::bars::Viewed;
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
#[serde(try_from = "Spelled")]
pub(crate) struct Entry {
    id: DetailNumber,
    title: Shown,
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
    title: Shown,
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
        under: Vec<Location>,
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

#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Delta(i64);

#[derive(Deserialize, Clone, Copy, Debug)]
pub(crate) struct Lines(u32);

impl Delta {
    pub fn net(added: impl Iterator<Item = Lines>, deleted: impl Iterator<Item = Lines>) -> Delta {
        let gained: i64 = added.map(|lines| i64::from(lines.0)).sum();
        Delta(gained - deleted.map(|lines| i64::from(lines.0)).sum::<i64>())
    }
}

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

#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Choice(NonZeroU32);

#[derive(Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Prose(String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lane {
    Core,
    Thesis,
    Secondary,
}

impl Spec {
    pub fn lane(&self, detail: &Detail) -> Option<Lane> {
        self.details.iter().find_map(|entry| entry.cited(&self.project, detail)).map(Entry::lane)
    }

    pub fn finishing(&self, detail: &Detail) -> Option<&Spec> {
        let cited = self.details.iter().find_map(|entry| entry.cited(&self.project, detail));
        cited.filter(|entry| entry.status == Status::Done).map(|_done| self)
    }

    pub fn ready(&self, detail: &Detail) -> Option<Lane> {
        let settled = |before: &DetailNumber| {
            self.details.iter().any(|entry| entry.id == *before && entry.status != Status::Open)
        };
        let cited = self.details.iter().find_map(|entry| entry.cited(&self.project, detail));
        cited.filter(|entry| entry.status == Status::Open && entry.after.iter().all(settled)).map(Entry::lane)
    }

    pub fn title(&self, detail: &Detail) -> Option<Shown> {
        let cited = self.details.iter().find_map(|entry| entry.cited(&self.project, detail));
        cited.map(|entry| entry.title.clone())
    }

    pub fn missed(&self, detail: &Detail, viewed: &Viewed, checks: &[Check]) -> Vec<Missed> {
        let cited = self.details.iter().find_map(|entry| entry.cited(&self.project, detail));
        cited.map_or_default(|entry| entry.missed(detail, viewed, checks))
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
    fn cited(&self, project: &Project, detail: &Detail) -> Option<&Entry> {
        Some(self).filter(|entry| Detail::new(project.clone(), entry.id) == *detail)
    }

    fn lane(&self) -> Lane {
        match &self.kind {
            Kind::Feature(Feature { tier: Tier::Core, .. }) => Lane::Core,
            Kind::Feature(Feature { tier: Tier::Secondary, .. }) => Lane::Secondary,
            Kind::Thesis(_) => Lane::Thesis,
        }
    }

    fn missed(&self, detail: &Detail, viewed: &Viewed, checks: &[Check]) -> Vec<Missed> {
        let bars = match &self.kind {
            Kind::Thesis(thesis) => thesis.bars.as_slice(),
            Kind::Feature(_) => &[],
        };
        bars.iter().filter_map(|bar| bar.missed(detail, viewed, checks)).collect()
    }
}

impl Bar {
    fn missed(&self, cited: &Detail, viewed: &Viewed, checks: &[Check]) -> Option<Missed> {
        let detail = cited.clone();
        match self {
            Bar::Passes { check } => {
                let passed = checks.iter().any(|ran| ran.passed(check).is_some());
                (!passed).then(|| Missed::Unpassed { detail, check: check.clone() })
            }
            Bar::NetLines { ruled: Some(_ruling), .. } | Bar::Judged { ruled: Some(_ruling), .. } => None,
            Bar::NetLines { under, at_most, ruled: None } => {
                let measured = viewed.net(under);
                (!(..=*at_most).contains(&measured)).then_some(Missed::NetLines { detail, measured, at_most: *at_most })
            }
            Bar::Judged { ruled: None, .. } => Some(Missed::Unjudged { detail }),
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
