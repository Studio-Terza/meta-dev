use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use design_messages::{Branching, Headed, PullDetail, PullId, PullRow, Standing};
use file_ports::Location;
use gh_ports::{Workflow, Workflowed};
use grammar::shell::{Directory, Plain, Reach};
use newtype::{Newtype, Ours, Wrapping};
use pipeline::{Measure, Stepping, Walk};
use transcript_ports::{Instant, Trigger};

use crate::cli::failure::Failure;
use crate::cli::request::Given;
use crate::cli::request::cited::{Detail, DetailNumber, Project};
use crate::cli::request::spec::{Entry, Lane, Spec, Status};
use crate::cli::{Count, Counting};

#[derive(Ours, serde::Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Value {
    Feature(Featured),
    Unpulled(Headed),
    Discussion,
    Overhead,
    OwnGoal(Goal),
}

#[derive(Ours, serde::Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Featured {
    pull: PullId,
    details: Vec<Laned>,
}

#[derive(Ours, serde::Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Laned {
    detail: Detail,
    lane: Laning,
}

#[derive(Ours, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Laning {
    Core,
    Secondary,
    Thesis,
    Unspecced,
}

#[derive(Ours, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Goal {
    ClosedPull(PullId),
    Restart,
}

#[derive(Debug)]
struct Sighting {
    root: Location,
    branch: Headed,
    at: Instant,
}

#[derive(Debug)]
struct Stepped(Location);

#[derive(Newtype, Debug)]
struct Resolved(String);

impl Stepping for Stepped {
    type Item = Resolved;

    fn stepped(self, step: Resolved) -> Stepped {
        Stepped(self.0.join(step.0))
    }
}

#[derive(Debug)]
struct Pull {
    number: PullId,
    state: Standing,
    details: Vec<Detail>,
}

#[derive(Debug)]
pub struct Worktrees {
    sightings: Vec<Sighting>,
    pulls: BTreeMap<Headed, Pull>,
}

impl Worktrees {
    pub fn of(branchings: &[Branching], pulls: &[PullRow], details: &[PullDetail]) -> Result<Worktrees, Failure> {
        let sightings = branchings.iter().flat_map(Sighting::of).collect();
        let read = details.iter().map(|row| {
            let detail = Worktrees::cited(row).ok_or(Failure::Uncited { pull: row.pull() })?;
            Ok(BTreeMap::from([(row.pull(), vec![detail])]))
        });
        let held = read.collect::<Result<Vec<BTreeMap<PullId, Vec<Detail>>>, Failure>>()?;
        let cited: BTreeMap<PullId, Vec<Detail>> = BTreeMap::total(held);
        let pulled = pulls.iter().map(|row| {
            let named = cited.get(&row.number()).cloned().unwrap_or_default();
            (row.branch().clone(), Pull { number: row.number(), state: row.state(), details: named })
        });
        Ok(Worktrees { sightings, pulls: pulled.collect() })
    }

    fn cited(row: &PullDetail) -> Option<Detail> {
        let read = (Project::try_new(row.project().inner().clone()), u32::try_from(*row.detail().inner()));
        match read {
            (Ok(project), Ok(number)) => {
                NonZeroU32::new(number).map(|held| Detail::new(project, DetailNumber::new(held)))
            }
            (Ok(_project), Err(_unsized)) => None,
            (Err(_unnamed), Ok(_number)) => None,
            (Err(_unnamed), Err(_unsized)) => None,
        }
    }

    pub fn ran(&self, runs: &[Workflowed]) -> Result<BTreeMap<PullId, Count>, Failure> {
        let counted = runs.iter().filter(|run| run.workflow() == Workflow::Ci).map(|run| {
            let attempts = match usize::try_from(run.attempt().get()) {
                Ok(attempts) => attempts,
                Err(_unsized) => return Err(Failure::Unsized { what: Counting::Attempts }),
            };
            let pull = self.pulls.get(&Headed::new(run.branch().as_ref().to_owned()));
            Ok(BTreeMap::from_iter(pull.map(|named| (named.number, Count::new(attempts)))))
        });
        let held = counted.collect::<Result<Vec<BTreeMap<PullId, Count>>, Failure>>()?;
        Ok(BTreeMap::total(held))
    }

    pub fn projects(&self) -> Vec<Given> {
        let projects: BTreeSet<&Project> =
            self.pulls.values().flat_map(|pull| pull.details.iter().map(Detail::project)).collect();
        projects.into_iter().map(|project| Given::default().spec(project)).collect()
    }

    pub fn valued(&self, place: Option<&Location>, at: &Instant, trigger: Option<Trigger>, specs: &[Spec]) -> Value {
        let branch = place.and_then(|here| self.branch(here, at));
        let pull = branch.and_then(|named| self.pulls.get(named));
        match (trigger, branch, pull) {
            (Some(Trigger::Restarted), _, _) => Value::OwnGoal(Goal::Restart),
            (_, _, Some(closed)) if closed.state == Standing::Closed => Value::OwnGoal(Goal::ClosedPull(closed.number)),
            (_, _, Some(open)) => Value::Feature(Featured { pull: open.number, details: Laned::each(open, specs) }),
            (_, Some(named), None) => Value::Unpulled(named.clone()),
            (Some(Trigger::Owner), None, _) => Value::Discussion,
            (
                Some(
                    Trigger::HookBlock
                    | Trigger::Tick
                    | Trigger::Spawned
                    | Trigger::Delegated
                    | Trigger::Forked
                    | Trigger::Compacted
                    | Trigger::Notification
                    | Trigger::Peer
                    | Trigger::Continued
                    | Trigger::Unclassified,
                )
                | None,
                None,
                _,
            ) => Value::Overhead,
        }
    }

    pub fn directed(cwd: &Location, directory: &Directory) -> Option<Location> {
        match directory {
            Directory::Started => Some(cwd.clone()),
            Directory::Changed(steps) => {
                let resolved: Option<Vec<String>> = steps.iter().map(|step| step.resolved(|_unset| None)).collect();
                let parts = resolved.map(|read| read.into_iter().map(Resolved));
                parts.map(|named| Walk::stepped(Stepped(cwd.clone()), named).0.normalized())
            }
            Directory::Unknown => None,
        }
    }

    pub fn branch(&self, here: &Location, at: &Instant) -> Option<&Headed> {
        let within: Vec<&Sighting> = self.sightings.iter().filter(|seen| here.under(&seen.root).is_some()).collect();
        let depth = within.iter().map(|seen| seen.root.components().count()).max()?;
        let deepest: Vec<&Sighting> =
            within.into_iter().filter(|seen| seen.root.components().count() == depth).collect();
        let before = deepest.iter().filter(|seen| seen.at <= *at).max_by_key(|seen| &seen.at);
        let first = || deepest.iter().min_by_key(|seen| &seen.at);
        before.or_else(first).map(|seen| &seen.branch)
    }
}

impl Sighting {
    fn of(row: &Branching) -> Vec<Sighting> {
        let cwd = Location::from(row.place().inner().as_str());
        match Plain::read(row.target().read(), Reach::Compound) {
            Ok(read) => read
                .branched()
                .iter()
                .filter_map(|made| {
                    let root = Worktrees::directed(&cwd, made.directory())?;
                    Some(Sighting { root, branch: Headed::new(made.branch().to_owned()), at: row.at().clone() })
                })
                .collect(),
            Err(_unread) => Vec::new(),
        }
    }
}

impl Featured {
    pub fn pull(&self) -> PullId {
        self.pull
    }

    pub fn details(&self) -> &[Laned] {
        &self.details
    }
}

impl Laned {
    fn each(pull: &Pull, specs: &[Spec]) -> Vec<Laned> {
        pull.details
            .iter()
            .map(|detail| {
                let entry = specs.iter().find_map(|spec| spec.entry(detail));
                let lane = match entry.map(Entry::lane) {
                    Some(Lane::Core) => Laning::Core,
                    Some(Lane::Secondary) => Laning::Secondary,
                    Some(Lane::Thesis) => Laning::Thesis,
                    None => Laning::Unspecced,
                };
                Laned { detail: detail.clone(), lane }
            })
            .collect()
    }
}

impl Value {
    pub fn featured(&self) -> Option<&Featured> {
        match self {
            Value::Feature(featured) => Some(featured),
            Value::Unpulled(_) | Value::Discussion | Value::Overhead | Value::OwnGoal(_) => None,
        }
    }

    pub fn closed(&self, specs: &[Spec]) -> Option<&Featured> {
        let featured = self.featured()?;
        let core: Vec<&Laned> = featured.details.iter().filter(|laned| laned.lane == Laning::Core).collect();
        let done = |laned: &&Laned| {
            specs.iter().find_map(|spec| spec.entry(&laned.detail)).map(Entry::status) == Some(Status::Done)
        };
        (!core.is_empty() && core.iter().all(done)).then_some(featured)
    }

    pub fn pull(&self) -> Option<PullId> {
        match self {
            Value::Feature(featured) => Some(featured.pull),
            Value::OwnGoal(Goal::ClosedPull(pull)) => Some(*pull),
            Value::Unpulled(_) | Value::Discussion | Value::Overhead | Value::OwnGoal(Goal::Restart) => None,
        }
    }

    pub fn wasted(&self) -> Option<&Value> {
        Some(self).filter(|value| matches!(value, Value::Overhead | Value::OwnGoal(_)))
    }
}
