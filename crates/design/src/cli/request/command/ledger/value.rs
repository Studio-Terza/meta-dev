use std::collections::{BTreeMap, BTreeSet};

use cites::{Cites, PullNumber};
use file_ports::Location;
use gh_ports::{HeadName, PullState, Workflow};
use grammar::shell::{Act, Assignments, Directory, Reach};
use invariants::Ignoring;
use json_derive::Ours;
use newtype::Newtype;
use newtype_derive::Newtype;
use pipeline::{Measure, Stepping, Walk};
use port_derive::Op;
use store_derive::{Columns, Statement};
use store_ports::{Batch, Execute, Fetches, Query, Statement, StoreFailure, Written};
use transcript_ports::{Body, Instant, Trigger, WorkingDirectory};

use super::turns::Bound;
use crate::cli::Count;
use crate::cli::request::cited::Detail;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::spec::{Lane, Spec};

#[derive(Debug, Columns)]
struct Branching {
    place: WorkingDirectory,
    at: Instant,
    target: Body,
}

#[derive(Debug, Statement)]
#[statement(
    r#"
SELECT
  c.place AS "place!",
  c.at,
  t.target AS "target!"
FROM
  tool_uses t
  JOIN calls c ON c.message = t.message
WHERE
  t.name = 'Bash'
  AND c.place IS NOT NULL
  AND (
    t.target LIKE '%worktree add%'
    OR t.target LIKE '%switch -%'
    OR t.target LIKE '%checkout -%'
  )
ORDER BY
  c.at
"#,
    Row = Branching
)]
struct AllBranchings;

#[derive(Clone, Copy, Debug, Op)]
pub struct Sightings;

#[derive(Debug, Columns)]
struct PullRow {
    number: PullNumber,
    branch: HeadName,
    state: PullState,
}

#[derive(Debug, Statement)]
#[statement(
    r#"
SELECT
  number,
  branch,
  state
FROM
  pulls
ORDER BY
  number
"#,
    Row = PullRow
)]
struct AllPulls;

#[derive(Clone, Copy, Debug, Op)]
pub struct Pulls;

#[derive(Debug, Statement)]
#[statement(
    r#"
INSERT INTO
  pulls (number, branch, state)
VALUES
  (?1, ?2, ?3)
ON CONFLICT (number) DO UPDATE
SET
  state = excluded.state
WHERE
  state != excluded.state
"#
)]
struct PulledRow<'pulled> {
    number: PullNumber,
    branch: &'pulled HeadName,
    state: PullState,
}

#[derive(Debug, serde::Deserialize)]
pub struct Pulled {
    number: PullNumber,
    state: PullState,
    #[serde(rename = "headRefName")]
    branch: HeadName,
    body: Cites,
}

#[derive(Debug, Op)]
pub struct Worked(Vec<Pulled>);

#[derive(Debug, serde::Deserialize)]
pub struct Gated {
    #[serde(rename = "workflowName")]
    workflow: Workflow,
    #[serde(rename = "headBranch")]
    branch: HeadName,
    attempt: Count,
}

#[derive(Ours, serde::Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Value {
    Feature { pull: PullNumber, details: Vec<Laned> },
    Unpulled(HeadName),
    Discussion,
    Overhead,
    OwnGoal(Goal),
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
    ClosedPull(PullNumber),
    Restart,
}

#[derive(Debug)]
pub struct Sighting {
    root: Location,
    branch: HeadName,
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
    number: PullNumber,
    state: PullState,
    details: Vec<Detail>,
}

#[derive(Debug)]
pub struct Opened(Vec<PullRow>);

#[derive(Debug)]
pub struct Runs(BTreeMap<PullNumber, Count>);

#[derive(Debug)]
pub struct Worktrees {
    sightings: Vec<Sighting>,
    pulls: BTreeMap<HeadName, Pull>,
}

impl Query for Sightings {
    type Rows = Vec<Sighting>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Vec<Sighting>, StoreFailure> {
        Ok(statements.rows(AllBranchings.prepared())?.iter().flat_map(Sighting::of).collect())
    }
}

impl Query for Pulls {
    type Rows = Opened;

    fn rows(self, statements: &mut impl Fetches) -> Result<Opened, StoreFailure> {
        statements.rows(AllPulls.prepared()).map(Opened)
    }
}

impl From<Vec<Pulled>> for Worked {
    fn from(pulls: Vec<Pulled>) -> Worked {
        Worked(pulls)
    }
}

impl Batch for Worked {
    type Failure = StoreFailure;

    type Done = Written;

    fn written(self, statements: &mut impl Execute) -> Result<Written, StoreFailure> {
        let pulled = self.0.iter().map(|Pulled { number, state, branch, .. }| {
            PulledRow { number: *number, branch, state: *state }.prepared()
        });
        statements.written(pulled.chain(self.0.iter().flat_map(|pull| pull.body.filed(pull.number))))
    }
}

impl Worktrees {
    pub fn of(sightings: Vec<Sighting>, opened: Opened, cited: &BTreeMap<PullNumber, Vec<Detail>>) -> Worktrees {
        let pulls = opened.0.into_iter().map(|PullRow { number, branch, state }| {
            (branch, Pull { number, state, details: cited.get(&number).cloned().unwrap_or_default() })
        });
        Worktrees { sightings, pulls: pulls.collect() }
    }

    pub fn ran(&self, runs: &[Gated]) -> Runs {
        Runs(BTreeMap::total(runs.iter().filter(|run| run.workflow == Workflow::Ci).filter_map(|run| {
            let pull = self.pulls.get(&run.branch)?;
            Some(BTreeMap::from([(pull.number, run.attempt)]))
        })))
    }

    pub fn projects(&self) -> BTreeSet<Location> {
        self.pulls.values().flat_map(|pull| pull.details.iter().map(Detail::spec)).collect()
    }

    pub fn valued(&self, place: Option<&Location>, at: &Instant, trigger: Option<Trigger>, specs: &[Spec]) -> Value {
        let seen = place.and_then(|here| Sighting::nearest(&self.sightings, here, at));
        let pull = seen.and_then(|sighting| self.pulls.get(&sighting.branch));
        match (trigger, seen, pull) {
            (Some(Trigger::Restarted), _, _) => Value::OwnGoal(Goal::Restart),
            (_, _, Some(closed)) if closed.state == PullState::Closed => {
                Value::OwnGoal(Goal::ClosedPull(closed.number))
            }
            (_, _, Some(open)) => Value::Feature { pull: open.number, details: Laned::each(open, specs) },
            (_, Some(sighting), None) => Value::Unpulled(sighting.branch.clone()),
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
                let resolved: Option<Vec<String>> =
                    steps.iter().map(|step| step.resolved(&Assignments::default())).collect();
                let parts = resolved.map(|read| read.into_iter().map(Resolved));
                parts.map(|named| Walk::stepped(Stepped(cwd.clone()), named).0.normalized())
            }
            Directory::Unknown => None,
        }
    }

    pub fn within(&self, here: Location, at: &Instant) -> Option<Location> {
        Sighting::nearest(&self.sightings, &here, at).is_some().then_some(here)
    }
}

impl Runs {
    pub fn bound(&self, pull: PullNumber, at_most: Count) -> Bound<Count> {
        Bound::of(self.0.get(&pull).copied().unwrap_or_default(), at_most)
    }
}

impl Sighting {
    fn of(row: &Branching) -> Vec<Sighting> {
        let cwd = Location::from(row.place.to_string());
        let read = Act::read(&row.target.to_string(), Reach::Compound);
        let acts = read.ignoring(Ignored::Unclassed).unwrap_or_default();
        acts.into_iter()
            .filter_map(|act| {
                let Act::Branched { directory, branch } = act else { return None };
                let root = Worktrees::directed(&cwd, &directory)?;
                Some(Sighting { root, branch: HeadName::new(branch), at: row.at.clone() })
            })
            .collect()
    }

    fn nearest<'seen>(sightings: &'seen [Sighting], here: &Location, at: &Instant) -> Option<&'seen Sighting> {
        let within: Vec<&Sighting> = sightings.iter().filter(|seen| here.under(&seen.root).is_some()).collect();
        let depth = within.iter().map(|seen| seen.root.components().count()).max()?;
        let deepest: Vec<&Sighting> =
            within.into_iter().filter(|seen| seen.root.components().count() == depth).collect();
        let before = deepest.iter().filter(|seen| seen.at <= *at).max_by_key(|seen| &seen.at);
        let first = || deepest.iter().min_by_key(|seen| &seen.at);
        before.or_else(first).copied()
    }
}

impl Laned {
    fn each(pull: &Pull, specs: &[Spec]) -> Vec<Laned> {
        pull.details
            .iter()
            .map(|detail| {
                let lane = match specs.iter().find_map(|spec| spec.lane(detail)) {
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
    pub fn closed(&self, specs: &[Spec]) -> Option<&Value> {
        let Value::Feature { details, .. } = self else { return None };
        let core: Vec<&Laned> = details.iter().filter(|laned| laned.lane == Laning::Core).collect();
        let done = |laned: &&Laned| specs.iter().any(|spec| spec.finishing(&laned.detail).is_some());
        (!core.is_empty() && core.iter().all(done)).then_some(self)
    }

    pub fn wasted(&self) -> Option<&Value> {
        Some(self).filter(|value| matches!(value, Value::Overhead | Value::OwnGoal(_)))
    }
}
