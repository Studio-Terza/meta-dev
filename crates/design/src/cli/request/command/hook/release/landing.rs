use std::collections::BTreeMap;
use std::fmt;

use console_ports::Shown;
use design_messages::{AgentId, Reporter};
use dispatch_ports::Unanswered;
use file_ports::Kind;
use gh_ports::{Listed, PullList, PullNumber};
use invariants::Ignoring;
use json_ports::JsonFailure;
use machine::{Edge, Ended, Fetch, Next, Patch, Refusal, Stat, State};
use newtype::Wrapping;
use toml_ports::Toml;

use super::super::super::Ground;
use super::super::emit::{Applied, Applying, Emitted};
use super::super::reply::Reply;
use super::follow::{Followed, Listing, Opens, Owned};
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Complaint, Given, Held, InstallStep, Local, Place, Queue};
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
#[edge(on = Vec<Followed>, to = Drained<'ground>, by = Settled::followed)]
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
    pub queue: Result<Queue, Failure>,
}

#[derive(State, Debug)]
#[state(to = Settling<'ground>, by = Draining::drained)]
pub(super) struct Draining<'ground> {
    #[asks]
    listed: PullList,
    releasing: Releasing<'ground>,
    landing: Landing,
}

#[derive(State, Debug)]
#[state(to = Applying<Recording>, by = Settling::settled)]
pub(super) struct Settling<'ground> {
    #[asks]
    asks: (Vec<Stat>, Vec<Fetch<Reporter>>),
    releasing: Releasing<'ground>,
    landing: Landing,
    landed: Vec<Listed>,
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

#[derive(Debug)]
struct Woken {
    pull: PullNumber,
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

    pub(super) fn settling(self, landing: Landing, landed: Vec<Listed>) -> Settling<'ground> {
        let stats = self.directories().iter().map(|directory| Stat(self.ground.resolved(directory).file())).collect();
        let reporters = landing.pulls(self.pull).into_iter().map(|pull| Fetch(Reporter::new(pull))).collect();
        Settling { asks: (stats, reporters), releasing: self, landing, landed }
    }

    fn directories(&self) -> Vec<Given> {
        self.queue.as_ref().map_or_default(Queue::directories)
    }

    fn drained(self, landing: Landing) -> Drained<'ground> {
        match self.queue.as_ref().map(Queue::open) {
            Ok(Some(_open)) => {
                let listed = PullList { directory: self.repository.inner().clone() };
                Drained::Draining(Draining { listed, releasing: self, landing })
            }
            Ok(None) | Err(_) => Drained::Settling(self.settling(landing, Vec::new())),
        }
    }
}

impl<'ground> Settled<'ground> {
    fn followed(self, followed: Vec<Followed>) -> Drained<'ground> {
        let Settled { releasing, released, installed } = self;
        releasing.drained(Landing::Merged { released, installed, followed })
    }
}

impl<'ground> Draining<'ground> {
    fn drained(self, listed: Result<Vec<Listed>, Unanswered<JsonFailure>>) -> Settling<'ground> {
        let Draining { releasing, landing, .. } = self;
        releasing.settling(landing, listed.ignoring(Ignored::Undrained).unwrap_or_default())
    }
}

impl Settling<'_> {
    fn settled(self, (kinds, reporters): (Vec<Kind>, Vec<Result<Option<AgentId>, Refusal>>)) -> Applying<Recording> {
        let Settling { releasing, landing, landed, .. } = self;
        let Releasing { ground, directory, pull, local, queue, .. } = releasing;
        let rendered = ground.rendered(&directory);
        let unqueued = landing.escalated(Queue::default(), &rendered, pull);
        let mut reported = reporters.into_iter().map(|read| read.ignoring(Ignored::Unreported).flatten());
        let told = match &landing {
            Landing::Merged { followed, .. } => Told {
                woken: reported.next().flatten().map(|agent| Woken { pull, agent }),
                followed: followed.iter().zip(reported).map(|(follow, agent)| follow.owned(agent)).collect(),
            },
            Landing::Unmerged | Landing::Unviewed(_) => Told { woken: None, followed: Vec::new() },
        };
        let directories = queue.as_ref().map_or_default(Queue::directories);
        let gone: BTreeMap<Given, Kind> = directories.into_iter().zip(kinds).collect();
        let recording =
            |unplaced| Recording { pull, unqueued: unqueued.clone(), unplaced, told, outcome: landing.outcome() };
        match (&local.queue, queue) {
            (Some(file), Ok(read)) => {
                let cleared = landing.cleared(read.clone());
                let drained = cleared.drained(&landed, |given| gone.get(given).copied().unwrap_or(Kind::File));
                let patch = Queue::between(&read, &landing.escalated(drained, &rendered, pull));
                Emitted::new(Some((ground.resolved(file), patch)), Vec::new()).applied(recording(Ok(())))
            }
            (Some(_file), Err(failure)) => Emitted::default().applied(recording(Err(failure))),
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
            (Err(failure), _told) => Reply::Block { reason: Shown::said(Unrecorded { pull, unqueued, failure }) },
            (Ok(()), Some(said)) => Reply::Context { told: said, outcome },
            (Ok(()), None) => Reply::Pass(outcome),
        }))
    }
}

impl Told {
    fn said(&self) -> Option<Shown> {
        (self.woken.is_some() || !self.followed.is_empty()).then(|| Shown::said(self))
    }
}

impl fmt::Display for Told {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let woken = self.woken.iter().map(ToString::to_string);
        let lines: Vec<String> = woken.chain(self.followed.iter().map(ToString::to_string)).collect();
        formatter.write_str(&lines.join("\n"))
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

    fn cleared(&self, queue: Queue) -> Queue {
        match self {
            Landing::Merged { installed: Ok(_settings), .. } => queue.installed(),
            Landing::Merged { installed: Err(_), .. } | Landing::Unmerged | Landing::Unviewed(_) => queue,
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

impl fmt::Display for Unrecorded {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Unrecorded { pull, unqueued, failure } = self;
        write!(formatter, "The release of #{pull} could not be recorded in the queue: {failure}")?;
        match Toml::written(unqueued) {
            Ok(items) if unqueued.open().is_some() => {
                write!(formatter, "\nFix the queue, then add what the release would have queued:\n{items}")
            }
            Ok(_) | Err(_) => Ok(()),
        }
    }
}

impl fmt::Display for Woken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Merged #{} → {}", self.pull, self.agent)
    }
}
