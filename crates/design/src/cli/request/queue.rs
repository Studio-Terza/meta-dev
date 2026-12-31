use std::collections::BTreeMap;

use cites::Cites;
use console_ports::Shown;
use file_ports::{Kind, Location, Root, Text};
use gh_ports::{HeadName, PullNumber, PullState, Workflow};
use invariants::Ignoring;
use json_derive::Ours;
use machine::{Enters, Keyed, Read, Refusal, Stat, Written};
use machine_derive::Keyed;
use newtype_derive::{Deserialize, Serialize};
use toml_ports::Toml;

pub(crate) use super::cited::{Detail, DetailNumber, MessageRef, Project};
use super::ignored::Ignored;
use super::local::Local;
use super::spec::{Lane, Spec};
use crate::cli::failure::Failure;

#[derive(Clone, Debug, Default, Keyed, Ours, PartialEq, Eq)]
#[keyed(list = "item")]
pub(crate) struct Queue {
    #[keyed(tag = "spec")]
    specs: BTreeMap<Detail, Awaited>,
    #[keyed(tag = "pull")]
    pulls: BTreeMap<PullNumber, Watched>,
    #[keyed(tag = "escalation")]
    escalations: BTreeMap<Scope, Escalated>,
    #[keyed(tag = "ruling")]
    rulings: BTreeMap<Asked, Ruling>,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
pub(crate) struct Awaited {
    project: Project,
    detail: DetailNumber,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    landed: Option<Vec<PullNumber>>,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
#[serde(transparent)]
pub(crate) struct Watched(PullNumber);

#[derive(Clone, Debug, Ours, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Scope {
    Target(Target),
    Question(Detail),
    Directory(Location),
}

#[derive(Clone, Debug, Ours, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Asked {
    asked: MessageRef,
    ruled: Option<MessageRef>,
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Segment(String);

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
pub(crate) struct Escalated {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    at: Option<Target>,
    cause: Cause,
    from: Location,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Target {
    Pull(PullNumber),
    Branch(HeadName),
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Cause {
    Blocked,
    Blocker(Blocker),
    Repeated(Workflow),
    Rerun(Workflow),
    Cancelled(Workflow),
    Conflicting,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Blocker {
    Design(Function),
    Question(Detail),
    Infrastructure,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq, PartialOrd, Ord)]
#[serde(transparent)]
pub(crate) struct Function(Vec<Segment>);

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
pub(crate) struct Ruling {
    asked: MessageRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ruled: Option<MessageRef>,
}

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
pub struct Listed {
    number: PullNumber,
    state: PullState,
    title: Shown,
    #[serde(rename = "headRefName")]
    branch: HeadName,
    body: Cites,
}

#[derive(Ours, Debug, serde::Serialize)]
pub(crate) struct Scheduled {
    next: Detail,
    title: Option<Shown>,
}

pub(crate) trait Named {
    fn spec(&self, cited: &Detail) -> Option<Shown>;

    fn owner(&self, message: &MessageRef) -> Option<Shown>;
}

#[derive(Ours, Debug, serde::Serialize)]
#[serde(untagged)]
pub(crate) enum Open {
    Spec { spec: Awaited, title: Option<Shown> },
    Pull { pull: PullNumber, title: Option<Shown> },
    Escalation { escalation: Escalated, title: Option<Shown> },
    Ruling { ruling: Ruling, said: Option<Shown> },
}

impl Queue {
    pub fn heard(read: Result<Text, Refusal>) -> Result<Queue, Failure> {
        let text = read.ignoring(Ignored::Unqueued);
        text.map_or(Ok(Queue::default()), |queued| queued.decoded::<Toml, Queue>().map_err(Failure::Unparsed))
    }

    pub fn locked(locked: Result<Written, Refusal>, read: Result<Text, Refusal>) -> Result<Queue, Failure> {
        locked.map_err(Failure::Unqueued).and_then(|_locked| Queue::heard(read))
    }

    pub fn stats(&self, home: &Root) -> Vec<Stat> {
        self.directories().map(|path| Stat::new(home.joined(path))).collect()
    }

    pub fn reads(&self, local: &Local) -> Vec<Read> {
        local.reads(&self.specs.keys().map(Detail::spec).collect())
    }

    pub fn open(&self) -> Option<&Queue> {
        Some(self).filter(|queue| **queue != Queue::default())
    }

    #[must_use]
    pub fn drained(self, landed: &[Listed], kinds: Vec<Kind>) -> Queue {
        let paths = self.directories().zip(kinds);
        let stranded: Vec<Scope> = paths
            .filter(|(_path, kind)| *kind == Kind::Missing)
            .map(|(path, _kind)| Scope::Directory(path.clone()))
            .collect();
        let settled: Vec<&Listed> = landed.iter().filter(|listed| listed.state != PullState::Open).collect();
        let citing: Vec<Citation> = settled
            .iter()
            .filter(|listed| listed.state == PullState::Merged)
            .flat_map(|listed| {
                listed.body.completed().map(|detail| Citation { detail: detail.clone(), pull: listed.number })
            })
            .collect();
        let scoped: Vec<Scope> = settled.iter().flat_map(|listed| Scope::landed(listed)).chain(stranded).collect();
        let specs = self.specs.into_iter();
        let pulls = self.pulls.into_iter();
        Queue {
            specs: specs
                .filter_map(|(detail, awaited)| Some((detail, awaited.seen(&citing).unfinished(&citing)?)))
                .collect(),
            pulls: pulls.filter(|(pull, _watched)| settled.iter().all(|listed| listed.number != *pull)).collect(),
            escalations: self.escalations.into_iter().filter(|(scope, _held)| !scoped.contains(scope)).collect(),
            rulings: self.rulings.into_iter().filter(|(asked, _ruling)| asked.ruled.is_none()).collect(),
        }
    }

    pub fn scheduled(&self, specs: &[Spec], landed: &[Listed]) -> Option<Scheduled> {
        let kind = |detail: &Detail| specs.iter().find_map(|spec| spec.lane(detail));
        let merged = landed.iter().filter(|listed| listed.state == PullState::Merged);
        let last = merged.max_by_key(|listed| listed.number).and_then(|listed| listed.body.details().find_map(kind));
        let ready: Vec<(&Detail, Lane)> = self
            .specs
            .keys()
            .filter_map(|detail| Some((detail, specs.iter().find_map(|spec| spec.ready(detail))?)))
            .collect();
        let lanes: Vec<Lane> = ready.iter().map(|(_detail, lane)| *lane).collect();
        let turn = Lane::turn(last, &lanes)?;
        let (next, _lane) = ready.into_iter().find(|(_detail, lane)| *lane == turn)?;
        Some(Scheduled { next: next.clone(), title: specs.iter().find_map(|spec| spec.title(next)) })
    }

    pub fn listed(&self, landed: &[Listed], named: &impl Named) -> Vec<Open> {
        let titled =
            |pull: &PullNumber| landed.iter().find(|listed| listed.number == *pull).map(|listed| listed.title.clone());
        let pulled = |escalated: &Escalated| match &escalated.at {
            Some(Target::Pull(pull)) => titled(pull),
            Some(Target::Branch(_)) | None => None,
        };
        let specs =
            self.specs.iter().map(|(detail, spec)| Open::Spec { spec: spec.clone(), title: named.spec(detail) });
        let pulls = self.pulls.keys().map(|pull| Open::Pull { pull: *pull, title: titled(pull) });
        let escalations =
            self.escalations.values().map(|held| Open::Escalation { escalation: held.clone(), title: pulled(held) });
        let rulings = self
            .rulings
            .values()
            .map(|ruling| Open::Ruling { ruling: ruling.clone(), said: named.owner(&ruling.asked) });
        specs.chain(pulls).chain(escalations).chain(rulings).collect()
    }

    fn directories(&self) -> impl Iterator<Item = &Location> {
        self.escalations.keys().filter_map(|scope| match scope {
            Scope::Directory(path) => Some(path),
            Scope::Target(_) | Scope::Question(_) => None,
        })
    }
}

#[derive(Clone, Debug)]
struct Citation {
    detail: Detail,
    pull: PullNumber,
}

impl Awaited {
    fn seen(self, earlier: &[Citation]) -> Awaited {
        let awaiting = Detail::from(&self);
        let citing =
            || earlier.iter().filter(|citation| citation.detail == awaiting).map(|citation| citation.pull).collect();
        Awaited { landed: Some(self.landed.clone().unwrap_or_else(citing)), ..self }
    }

    fn unfinished(self, citing: &[Citation]) -> Option<Awaited> {
        let awaited = Detail::from(&self);
        let before: Vec<&PullNumber> = self.landed.iter().flatten().collect();
        let finished = |citation: &Citation| citation.detail == awaited && !before.contains(&&citation.pull);
        (!citing.iter().any(finished)).then_some(self)
    }
}

impl From<&Awaited> for Detail {
    fn from(awaited: &Awaited) -> Detail {
        Detail::new(awaited.project.clone(), awaited.detail)
    }
}

impl Enters<Queue> for Awaited {
    fn entered(self, queue: Queue) -> Queue {
        queue.placed(Detail::from(&self), self)
    }
}

impl Enters<Queue> for Watched {
    fn entered(self, queue: Queue) -> Queue {
        queue.placed(self.0, self)
    }
}

impl Enters<Queue> for Escalated {
    fn entered(self, queue: Queue) -> Queue {
        queue.placed(Scope::from(&self), self)
    }
}

impl Enters<Queue> for Ruling {
    fn entered(self, queue: Queue) -> Queue {
        queue.placed(Asked::from(&self), self)
    }
}

impl From<&Escalated> for Scope {
    fn from(escalated: &Escalated) -> Scope {
        match (&escalated.at, &escalated.cause) {
            (Some(target), _) => Scope::Target(target.clone()),
            (None, Cause::Blocker(Blocker::Question(detail))) => Scope::Question(detail.clone()),
            (
                None,
                Cause::Blocked
                | Cause::Blocker(Blocker::Design(_) | Blocker::Infrastructure)
                | Cause::Repeated(_)
                | Cause::Rerun(_)
                | Cause::Cancelled(_)
                | Cause::Conflicting,
            ) => Scope::Directory(escalated.from.clone()),
        }
    }
}

impl From<&Ruling> for Asked {
    fn from(ruling: &Ruling) -> Asked {
        Asked { asked: ruling.asked.clone(), ruled: ruling.ruled.clone() }
    }
}

impl Scope {
    fn landed(listed: &Listed) -> [Scope; 2] {
        [Scope::Target(Target::Pull(listed.number)), Scope::Target(Target::Branch(listed.branch.clone()))]
    }
}
