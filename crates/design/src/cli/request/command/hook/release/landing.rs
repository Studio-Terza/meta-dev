use std::fmt;

use console_ports::Shown;
use design_messages::{AgentId, PullNumber, Reporter};
use dispatch_ports::Unanswered;
use file_ports::Files;
use gh_ports::{Listed, PullList};
use invariants::Ignoring;
use json_ports::JsonFailure;
use machine::{Edge, Ended, Next, State};
use newtype::Wrapping;
use store_ports::Store;
use toml_ports::Toml;

use super::super::super::Ground;
use super::super::reply::Reply;
use super::follow::{Followed, Listing, Opens, Owned};
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Complaint, Given, Held, InstallStep, Place, Queue};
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
pub(super) enum Drained<'ground, F: Files, S: Store> {
    Ended(Ended<Result<Reply<'static>, Failure>>),
    Draining(Draining<'ground, F, S>),
}

#[derive(Edge, Debug)]
#[edge(on = Vec<Followed>, to = Drained<'ground, F, S>, by = Settled::followed)]
pub(super) struct Settled<'ground, F: Files, S: Store> {
    releasing: Releasing<'ground, F, S>,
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
pub(super) struct Releasing<'ground, F: Files, S: Store> {
    pub ground: &'ground Ground<'ground, F, S>,
    pub repository: Place,
    pub directory: Place,
    pub pull: PullNumber,
}

#[derive(State, Debug)]
#[state(to = Ended<Result<Reply<'static>, Failure>>, by = Draining::drained)]
pub(super) struct Draining<'ground, F: Files, S: Store> {
    #[asks]
    listed: PullList,
    releasing: Releasing<'ground, F, S>,
    landing: Landing,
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

impl<'ground, F: Files, S: Store> Releasing<'ground, F, S> {
    pub(super) fn finished(
        ground: &Ground<'_, F, S>,
        directory: &Place,
        pull: PullNumber,
        landing: &Landing,
        landed: &[Listed],
    ) -> Reply<'static> {
        let local = ground.local();
        let rendered = ground.rendered(directory);
        let unqueued = landing.escalated(Queue::default(), &rendered, pull);
        let recorded = match &local.queue {
            Some(file) => ground.queue(file).and_then(|read| {
                let cleared = landing.cleared(read.clone());
                let drained = cleared.drained(landed, |given| ground.kind(&ground.resolved(given)));
                let queue = landing.escalated(drained, &rendered, pull);
                (queue != read).then(|| ground.queued(file, &queue)).transpose().map(|_written| ())
            }),
            None => unqueued.open().map_or(Ok(()), |_escalated| Err(Failure::Unplaced)),
        };
        let reported =
            |merged: PullNumber| ground.store().read(Reporter::new(merged)).ignoring(Ignored::Unreported).flatten();
        let told = match landing {
            Landing::Merged { followed, .. } => Told {
                woken: reported(pull).map(|agent| Woken { pull, agent }),
                followed: followed.iter().map(|follow| follow.owned(reported(follow.pull()))).collect(),
            },
            Landing::Unmerged | Landing::Unviewed(_) => Told { woken: None, followed: Vec::new() },
        };
        match (recorded, told.said()) {
            (Err(failure), _told) => Reply::Block { reason: Shown::said(Unrecorded { pull, unqueued, failure }) },
            (Ok(()), Some(said)) => Reply::Context { told: said, outcome: landing.outcome() },
            (Ok(()), None) => Reply::Pass(landing.outcome()),
        }
    }

    pub(super) fn following(
        self,
        released: Result<Released, Holding>,
        installed: Result<Installed, Unmade>,
    ) -> Listing<Settled<'ground, F, S>> {
        let place = self.repository.clone();
        Opens::begun(place, Settled { releasing: self, released, installed })
    }

    pub(super) fn ended(&self, landing: &Landing) -> Ended<Result<Reply<'static>, Failure>> {
        Ended(Ok(Releasing::finished(self.ground, &self.directory, self.pull, landing, &[])))
    }

    fn drained(self, landing: Landing) -> Drained<'ground, F, S> {
        let local = self.ground.local();
        match local.queue.as_ref().map(|file| self.ground.queue(file)) {
            Some(Ok(queue)) if queue.open().is_some() => {
                let listed = PullList { directory: self.repository.inner().clone() };
                Drained::Draining(Draining { listed, releasing: self, landing })
            }
            Some(_) | None => {
                let finished = Releasing::finished(self.ground, &self.directory, self.pull, &landing, &[]);
                Drained::Ended(Ended(Ok(finished)))
            }
        }
    }
}

impl<'ground, F: Files, S: Store> Settled<'ground, F, S> {
    fn followed(self, followed: Vec<Followed>) -> Drained<'ground, F, S> {
        let Settled { releasing, released, installed } = self;
        releasing.drained(Landing::Merged { released, installed, followed })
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

impl<F: Files, S: Store> Draining<'_, F, S> {
    fn drained(self, listed: Result<Vec<Listed>, Unanswered<JsonFailure>>) -> Ended<Result<Reply<'static>, Failure>> {
        let Draining { releasing, landing, .. } = self;
        let landed = listed.ignoring(Ignored::Undrained).unwrap_or_default();
        Ended(Ok(Releasing::finished(releasing.ground, &releasing.directory, releasing.pull, &landing, &landed)))
    }
}

impl Landing {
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
