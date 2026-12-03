use std::collections::BTreeMap;

use console_ports::Shown;
use design_messages::{AgentId, Reporter};
use dispatch_ports::Unanswered;
use file_ports::{Kind, Text};
use gh_ports::{Listed, PullList, PullNumber};
use invariants::Ignoring;
use json_ports::JsonFailure;
use machine::{Edge, Ended, Fetch, Lock, Next, Read, Refusal, Stat, Written, steps};
use newtype::Wrapping;
use toml_ports::Toml;

use super::super::super::Ground;
use super::super::emit::{Applied, Emitted, Locked, Rewriting, Taken};
use super::super::reply::Reply;
use super::follow::{Followed, Listing, Opens, Owned};
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Complaint, Encoded, Given, Held, InstallStep, Local, Place, Queue, Reason};
use crate::{HookEvent, Outcome};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Released {
    Removed,
    Untouched,
}

#[derive(Debug)]
pub(super) enum Landing {
    Unmerged,
    Unviewed(Holding),
    Merged { released: Result<Released, Holding>, installed: Result<Installed, Unmade>, followed: Vec<Followed> },
}

#[derive(Next, Debug)]
pub(super) enum Drained<'ground> {
    Settling(Settling<'ground>),
    Draining(Draining<'ground>),
}

#[derive(Edge, Debug)]
#[edge(on = Vec<Followed>, to = Locking<'ground>, by = Settled::followed)]
pub(super) struct Settled<'ground> {
    releasing: Releasing<'ground>,
    released: Result<Released, Holding>,
    installed: Result<Installed, Unmade>,
}

#[derive(Debug)]
struct Told {
    woken: Option<Woken>,
    followed: Vec<Owned>,
}

#[derive(Debug)]
pub(super) struct Holding {
    held: Held,
    worktree: Option<Given>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Installed;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Unmade {
    step: InstallStep,
    said: Option<Complaint>,
}

#[derive(Debug)]
pub(super) struct Releasing<'ground> {
    pub ground: &'ground Ground<'ground>,
    pub repository: Place,
    pub directory: Place,
    pub pull: PullNumber,
    pub local: Local,
}

#[derive(Debug)]
pub(super) struct Opened {
    held: Option<Locked>,
    queue: Result<Queue, Failure>,
}

#[derive(Edge, Debug)]
#[edge(on = Applied, to = Ended<Result<Reply<'static>, Failure>>, by = Recording::recorded)]
pub(super) struct Recording {
    pull: PullNumber,
    unqueued: Queue,
    unplaced: Result<(), Failure>,
    told: Told,
    outcome: Outcome,
}

#[derive(Debug)]
struct Unrecorded {
    pull: PullNumber,
    unqueued: Queue,
    failure: Failure,
}

#[derive(newtype::Ours, serde::Serialize, Debug)]
struct Unqueued {
    unrecorded: PullNumber,
    failure: Reason,
}

#[derive(newtype::Ours, serde::Serialize, Debug)]
struct Woken {
    merged: PullNumber,
    agent: AgentId,
}

impl<'ground> Releasing<'ground> {
    pub(super) fn following(
        self,
        released: Result<Released, Holding>,
        installed: Result<Installed, Unmade>,
    ) -> Listing<Settled<'ground>> {
        let place = self.repository.clone();
        Opens::begun(place, Settled { releasing: self, released, installed })
    }

    pub(super) fn locking(self, landing: Landing) -> Locking<'ground> {
        let file = self.local.queue.as_ref().map(|file| self.ground.resolved(file));
        let (lock, read) =
            (file.as_ref().map(|place| Lock(place.file())), file.as_ref().map(|place| Read(place.file())));
        Locking { lock, read, releasing: self, landing }
    }

    fn settling(self, landing: Landing, opened: Opened, landed: Vec<Listed>) -> Settling<'ground> {
        let directories: Vec<Given> = opened.queue.iter().flat_map(Queue::directories).collect();
        let stats = directories.iter().map(|directory| Stat(self.ground.resolved(directory).file())).collect();
        let reporters = landing.pulls(self.pull).into_iter().map(|pull| Fetch(Reporter::new(pull))).collect();
        Settling { stats, reporters, releasing: self, landing, opened, landed }
    }
}

#[steps]
impl<'ground> Settled<'ground> {
    fn followed(self, followed: Vec<Followed>) -> Locking<'ground> {
        let Settled { releasing, released, installed } = self;
        releasing.locking(Landing::Merged { released, installed, followed })
    }

    #[asks(lock: Option<Lock>, read: Option<Read>)]
    pub(super) fn locking(
        releasing: Releasing<'ground>,
        landing: Landing,
        locked: Option<Result<Written, Refusal>>,
        read: Option<Result<Text, Refusal>>,
    ) -> Drained<'ground> {
        let file = releasing.local.queue.as_ref().map(|file| releasing.ground.resolved(file));
        let held = file.zip(locked.zip(read)).map(|(place, (lock, text))| Locked::held(place, lock, text));
        let opened =
            held.map_or(Opened { held: None, queue: Ok(Queue::default()) }, |Taken { locked: holding, queue }| {
                Opened { held: Some(holding), queue }
            });
        match opened.queue.as_ref().map(Queue::open) {
            Ok(Some(_open)) if matches!(landing, Landing::Merged { .. }) => {
                let listed = PullList { directory: releasing.repository.inner().clone() };
                Drained::Draining(Draining { listed, releasing, landing, opened })
            }
            Ok(Some(_) | None) | Err(_) => Drained::Settling(releasing.settling(landing, opened, Vec::new())),
        }
    }

    #[asks(listed: PullList)]
    pub(super) fn draining(
        releasing: Releasing<'ground>,
        landing: Landing,
        opened: Opened,
        listed: Result<Vec<Listed>, Unanswered<JsonFailure>>,
    ) -> Settling<'ground> {
        releasing.settling(landing, opened, listed.ignoring(Ignored::Undrained).unwrap_or_default())
    }

    #[asks(stats: Vec<Stat>, reporters: Vec<Fetch<Reporter>>)]
    pub(super) fn settling(
        releasing: Releasing<'ground>,
        landing: &Landing,
        opened: Opened,
        landed: &[Listed],
        kinds: Vec<Kind>,
        reporters: Vec<Result<Option<AgentId>, Refusal>>,
    ) -> Rewriting<Recording> {
        let Releasing { ground, directory, pull, .. } = releasing;
        let Opened { held, queue } = opened;
        let rendered = ground.rendered(&directory);
        let unqueued = landing.escalated(Queue::default(), &rendered, pull);
        let reported: Vec<Option<AgentId>> =
            reporters.into_iter().map(|read| read.ignoring(Ignored::Unreported).flatten()).collect();
        let told = match (landing, reported.split_first()) {
            (Landing::Merged { followed, .. }, Some((merged, rest))) => Told {
                woken: merged.clone().map(|agent| Woken { merged: pull, agent }),
                followed: followed.iter().zip(rest).map(|(follow, agent)| follow.owned(agent.clone())).collect(),
            },
            (Landing::Merged { .. }, None) | (Landing::Unmerged | Landing::Unviewed(_), _) => {
                Told { woken: None, followed: Vec::new() }
            }
        };
        let gone: BTreeMap<Given, Kind> = queue.iter().flat_map(Queue::directories).zip(kinds).collect();
        let recording =
            |unplaced| Recording { pull, unqueued: unqueued.clone(), unplaced, told, outcome: landing.outcome() };
        match (held, queue) {
            (Some(locked), Ok(read)) => {
                let drained =
                    read.clone().drained(landed, Some(pull), |given| gone.get(given).copied().unwrap_or(Kind::File));
                locked.rewritten(&read, &landing.escalated(drained, &rendered, pull)).applied(recording(Ok(())))
            }
            (Some(locked), Err(failure)) => Locked::released(Some(locked)).applied(recording(Err(failure))),
            (None, _queue) => {
                let unplaced = unqueued.open().map_or(Ok(()), |_escalated| Err(Failure::Unplaced));
                Emitted::default().applied(recording(unplaced))
            }
        }
    }
}

impl Recording {
    fn recorded(self, applied: Applied) -> Ended<Result<Reply<'static>, Failure>> {
        let Recording { pull, unqueued, unplaced, told, outcome } = self;
        Ended(Ok(match (unplaced.and(applied.queued), told.said()) {
            (Err(failure), _told) => Reply::Block { reason: Unrecorded { pull, unqueued, failure }.shown() },
            (Ok(()), Some(said)) => Reply::Context { told: said, outcome },
            (Ok(()), None) => Reply::Pass(outcome),
        }))
    }
}

impl Told {
    fn said(&self) -> Option<Shown> {
        let woken = Encoded::lines(&self.woken);
        let followed = Encoded::lines(&self.followed);
        let lines: Vec<&str> = [woken.read(), followed.read()].into_iter().filter(|said| !said.is_empty()).collect();
        (!lines.is_empty()).then(|| Shown::said(lines.join("\n")))
    }
}

impl Landing {
    fn pulls(&self, merged: PullNumber) -> Vec<PullNumber> {
        match self {
            Landing::Merged { followed, .. } => {
                [merged].into_iter().chain(followed.iter().map(|follow| follow.pull())).collect()
            }
            Landing::Unmerged | Landing::Unviewed(_) => Vec::new(),
        }
    }

    fn escalated(&self, queue: Queue, directory: &Given, pull: PullNumber) -> Queue {
        let held = |holding_in: Queue, holding: &Holding| {
            holding_in.kept(holding.worktree.as_ref().unwrap_or(directory), holding.held, pull)
        };
        match self {
            Landing::Unmerged => queue,
            Landing::Unviewed(holding) => held(queue, holding),
            Landing::Merged { released, installed, .. } => {
                let kept = match released {
                    Ok(_released) => queue,
                    Err(holding) => held(queue, holding),
                };
                match installed {
                    Ok(_settings) => kept,
                    Err(unmade) => kept.uninstalled(pull, unmade.step, unmade.said.clone()),
                }
            }
        }
    }

    fn outcome(&self) -> Outcome {
        match self {
            Landing::Unmerged => Outcome::Hooked(HookEvent::PostToolUse),
            Landing::Unviewed(_)
            | Landing::Merged { released: Err(_), .. }
            | Landing::Merged { installed: Err(_), .. } => Outcome::Escalated,
            Landing::Merged { released: Ok(Released::Removed), installed: Ok(_settings), .. } => Outcome::Released,
            Landing::Merged { released: Ok(Released::Untouched), installed: Ok(_settings), .. } => Outcome::Installed,
        }
    }
}

impl Holding {
    pub(super) fn kept(held: Held, worktree: Given) -> Holding {
        Holding { held, worktree: Some(worktree) }
    }
}

impl Unmade {
    pub(super) fn said(step: InstallStep, said: Option<Complaint>) -> Unmade {
        Unmade { step, said }
    }
}

impl From<Held> for Holding {
    fn from(held: Held) -> Holding {
        Holding { held, worktree: None }
    }
}

impl From<InstallStep> for Unmade {
    fn from(step: InstallStep) -> Unmade {
        Unmade { step, said: None }
    }
}

impl Unrecorded {
    const UNQUEUED: &'static str = "Fix the queue, then add these items the release would have queued:";

    fn shown(&self) -> Shown {
        let Unrecorded { pull, unqueued, failure } = self;
        let said = Encoded::lines([&Unqueued { unrecorded: *pull, failure: Reason::of(failure) }]);
        let items = unqueued.open().and_then(|open| Toml::written(open).ignoring(Ignored::Unencoded));
        let added = items.map_or_default(|toml| format!("\n{}\n{toml}", Unrecorded::UNQUEUED));
        Shown::said(format!("{}{added}", said.read()))
    }
}
