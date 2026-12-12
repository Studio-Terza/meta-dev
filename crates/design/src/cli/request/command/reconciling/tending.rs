use std::convert::Infallible;
use std::num::ParseIntError;

use claude_ports::Resume;
use claude_ports::running::{Matching, Running, Terminate};
use dispatch_ports::{Pid, Ran, Started, Unanswered};
use file_ports::{Location, Size, Stamp};
use gh_ports::{CommitSha, PullNumber, RunStatus, Workflow};
use git_ports::{Changes, StatusShort};
use invariants::Ignoring;
use machine::{Boxed, Driven, Edge, List, Refusal, Tail, Tailed};
use machine_derive::Next;
use newtype::Wrapping;
use reconcile::{Attempt, Decision, Observed, Restart, Session, Working};
use timer_ports::Timeout;
use transcript_ports::SessionId;

use super::super::harness::{Halt, Harness, Output, Task, Tasks};
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{BranchName, Detail, Encoded, Given, Line, Place, Sha};

#[derive(Debug)]
pub struct Tender;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Work {
    pub session: SessionId,
    pub transcript: Place,
    pub brief: Place,
    pub harness: Option<Place>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tended {
    Resumed,
    Refused,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Restarting {
    pub restart: Restart,
    pub state: State,
}

#[derive(json_derive::Ours, serde::Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub struct State {
    decisions: Vec<Woken>,
    pulls: Vec<Opened>,
    checkouts: Vec<Held>,
    #[serde(skip)]
    queued: Option<Detail>,
}

#[derive(json_derive::Ours, serde::Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
enum Woken {
    Failed { pull: PullNumber, head: Sha, workflow: Workflow },
    Merged { pull: PullNumber },
    Continue { detail: Detail },
}

#[derive(json_derive::Ours, serde::Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
struct Opened {
    pull: PullNumber,
    branch: BranchName,
    head: Sha,
    runs: Vec<Checked>,
}

#[derive(json_derive::Ours, serde::Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
struct Checked {
    workflow: Workflow,
    attempt: Attempt,
    status: RunStatus,
}

#[derive(json_derive::Ours, serde::Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
struct Held {
    checkout: Given,
    branch: BranchName,
    head: Sha,
    changes: Option<Vec<Line>>,
}

#[derive(Debug)]
pub struct Tends<K> {
    work: Work,
    workspace: Location,
    restarting: Restarting,
    then: K,
}

#[derive(Next, Debug)]
pub enum Surveyed<K: Edge<Tended>>
where
    K::Next: Driven,
{
    Terminating(Boxed<Terminating<K>>),
    Resuming(Boxed<Resuming<K>>),
}

#[derive(Next, Debug)]
pub enum Terminated<K: Edge<Tended>>
where
    K::Next: Driven,
{
    Done(K::Next),
    Resuming(Boxed<Resuming<K>>),
}

impl State {
    pub fn observed(observed: &Observed, queued: Option<Detail>) -> State {
        let sha = State::sha;
        let pulls = observed.pulls.iter().map(|pull| Opened {
            pull: pull.number,
            branch: BranchName::new(pull.branch.to_string()),
            head: sha(&pull.head),
            runs: observed
                .runs
                .iter()
                .filter(|run| run.branch == pull.branch && run.head == pull.head)
                .map(|run| Checked { workflow: run.workflow, attempt: run.attempt, status: run.status })
                .collect(),
        });
        let checkouts = observed.checkouts.iter().map(|checkout| Held {
            checkout: Given::new(checkout.path.clone()),
            branch: BranchName::new(checkout.branch.to_string()),
            head: sha(&checkout.head),
            changes: None,
        });
        State { decisions: Vec::new(), pulls: pulls.collect(), checkouts: checkouts.collect(), queued }
    }

    fn woken(self, decisions: &[Decision]) -> State {
        let queued = self.queued.clone();
        let woken = decisions.iter().filter_map(|decision| match *decision {
            Decision::Failed { pull, head, workflow } => {
                Some(Woken::Failed { pull, head: State::sha(&head), workflow })
            }
            Decision::Merged { pull } => Some(Woken::Merged { pull }),
            Decision::Continue => queued.clone().map(|detail| Woken::Continue { detail }),
        });
        State { decisions: woken.collect(), ..self }
    }

    fn sha(head: &CommitSha) -> Sha {
        Sha::new(head.to_string())
    }

    fn surveyed(self, changed: Vec<Result<Changes, Unanswered<Infallible>>>) -> State {
        let read = changed.into_iter().map(|answer| answer.ignoring(Ignored::Untended));
        let checkouts = self.checkouts.into_iter().zip(read);
        let lines = |seen: Changes| seen.lines().iter().cloned().map(Line::new).collect();
        let held = checkouts.map(|(held, changes)| Held { changes: changes.map(lines), ..held });
        State { checkouts: held.collect(), ..self }
    }
}

impl Work {
    const TAILED: u64 = 0;
    const SECONDS: u32 = 10;

    pub fn matching(&self, workspace: &Place) -> Matching {
        Matching { pattern: format!("--resume {}", self.session), directory: workspace.inner().clone() }
    }

    pub fn tail(&self) -> Tail {
        Tail(self.transcript.file(), Size::new(Work::TAILED), Timeout::new(Work::SECONDS))
    }

    pub fn folders(&self) -> Vec<List> {
        Harness::folders(self.harness.as_ref(), &self.transcript)
    }

    pub fn seen(matched: Vec<Option<Ran>>, tailed: Vec<Result<Tailed, Refusal>>) -> Option<Session> {
        let running = matched.into_iter().next().and_then(|ran| Running::seen(ran).ignoring(Ignored::Untended))?;
        let transcript = tailed.into_iter().next()?.ignoring(Ignored::Untended)?;
        let quiet = transcript.aged.since(Stamp::Touched);
        Some(Session { running: running.pids().to_vec(), quiet, working: Working::Idle })
    }

    pub fn worked(
        session: Option<Session>,
        outputs: Vec<Output>,
        tailed: Vec<Result<Tailed, Refusal>>,
    ) -> Option<Session> {
        let read = outputs.into_iter().zip(tailed).filter_map(|(output, tail)| {
            let Tailed { bytes, aged } = tail.ignoring(Ignored::Untended)?;
            Task::new(output, &bytes, aged)
        });
        let working = match Halt::from(&read.collect::<Tasks>()) {
            Halt::Live => Working::Live,
            Halt::Stalled | Halt::Overrun => Working::Idle,
        };
        session.map(|seen| Session { working, ..seen })
    }
}

impl<K: Edge<Tended>> Tends<K>
where
    K::Next: Driven,
{
    pub fn begun(work: Work, workspace: &Place, restarting: Restarting, then: K) -> Surveying<K> {
        let at = |held: &Held| StatusShort { directory: held.checkout.inner().clone() };
        let changes = restarting.state.checkouts.iter().map(at).collect();
        Surveying { changes, tends: Tends { work, workspace: workspace.inner().clone(), restarting, then } }
    }

    fn resumed(self) -> Resuming<K> {
        let said = Encoded::lines([&self.restarting.state]).read().to_owned();
        let Work { session, brief, .. } = self.work.clone();
        let resume = Resume { said, session, brief: brief.inner().clone(), directory: self.workspace.clone() };
        Resuming { resume, tends: self }
    }
}

#[derive(machine_derive::State, Debug)]
#[state(Next = Surveyed<K>, by = Tender::surveying)]
pub struct Surveying<K: Edge<Tended>>
where
    K::Next: Driven,
{
    #[asks]
    changes: Vec<StatusShort>,
    tends: Tends<K>,
}

#[derive(machine_derive::State, Debug)]
#[state(Next = Terminated<K>, by = Tender::terminating)]
pub struct Terminating<K: Edge<Tended>>
where
    K::Next: Driven,
{
    #[asks]
    terminate: Vec<Terminate>,
    tends: Tends<K>,
}

#[derive(machine_derive::State, Debug)]
#[state(Next = K::Next, by = Tender::resuming)]
pub struct Resuming<K: Edge<Tended>>
where
    K::Next: Driven,
{
    #[asks]
    resume: Resume,
    tends: Tends<K>,
}

impl Tender {
    pub fn surveying<K: Edge<Tended>>(
        Surveying { tends, .. }: Surveying<K>,
        changed: Vec<Result<Changes, Unanswered<Infallible>>>,
    ) -> Surveyed<K>
    where
        K::Next: Driven,
    {
        let Restarting { restart, state } = tends.restarting;
        let woken = match &restart {
            Restart::Resume(decisions) | Restart::Replace { decisions, .. } => decisions.as_slice(),
        };
        let restarting = Restarting { restart: restart.clone(), state: state.surveyed(changed).woken(woken) };
        let surveyed = Tends { restarting, ..tends };
        match restart {
            Restart::Resume(_decisions) => Surveyed::Resuming(Boxed::new(surveyed.resumed())),
            Restart::Replace { pids, .. } => {
                let directory = surveyed.workspace.clone();
                let terminate = pids.into_iter().map(|pid| Terminate { pid, directory: directory.clone() });
                Surveyed::Terminating(Boxed::new(Terminating { terminate: terminate.collect(), tends: surveyed }))
            }
        }
    }

    pub fn terminating<K: Edge<Tended>>(state: Terminating<K>, terminated: Vec<Option<Ran>>) -> Terminated<K>
    where
        K::Next: Driven,
    {
        let tends = state.tends;
        let refused = terminated.into_iter().find(|ran| ran.as_ref().and_then(Ran::succeeded).is_none());
        match refused {
            Some(_alive) => Terminated::Done(tends.then.take(Tended::Refused)),
            None => Terminated::Resuming(Boxed::new(tends.resumed())),
        }
    }

    pub fn resuming<K: Edge<Tended>>(state: Resuming<K>, started: Result<Started, Unanswered<ParseIntError>>) -> K::Next
    where
        K::Next: Driven,
    {
        let tends = state.tends;
        let tended = match started {
            Ok(_begun) => Tended::Resumed,
            Err(_unstarted) => Tended::Refused,
        };
        tends.then.take(tended)
    }
}

impl Restarting {
    pub fn pids(&self) -> Vec<Pid> {
        match &self.restart {
            Restart::Resume(_decisions) => Vec::new(),
            Restart::Replace { pids, .. } => pids.clone(),
        }
    }
}
