mod boundary;
mod install;

use std::fmt;

use design_messages::{AgentId, PullNumber, Reporter};
use dispatch_ports::Ran;
use file_ports::Files;
use gh_ports::{Landed, PullLanded, PullState};
use git_ports::{BranchDelete, Changes, Listing, StatusShort, WorktreeList, WorktreeRemove};
use invariants::Ignoring;
use store_ports::Store;
use timer_ports::Timeout;
use toml_ports::Toml;

use super::super::Ground;
use super::super::crew::{Asked, Cut, Tape};
use super::reply::{Hook, Reply};
use super::subagent::Hub;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Given, Held, Item, Place, Queue, Typed, Unread};
use crate::{HookEvent, Outcome};
use boundary::Tool;
pub use boundary::{Checkout, Used};
use console_ports::Shown;
use install::{Installed, Installing, Unmade};
use newtype::Wrapping;

#[derive(Debug)]
struct Releasing<'used, 'run, F: Files, S: Store> {
    repository: &'used Place,
    pull: PullNumber,
    ground: &'used Ground<'run, F, S>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Released {
    Removed,
    Untouched,
}

#[derive(Debug)]
enum Landing {
    Unmerged,
    Unviewed(Holding),
    Merged { released: Result<Released, Holding>, installed: Result<Installed, Unmade> },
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

#[derive(Debug)]
struct Misread {
    typed: Typed,
    path: Given,
    read: Unread,
}

#[derive(Debug)]
struct Holding {
    held: Held,
    worktree: Option<Given>,
}

impl Hook for Used {
    fn answered<F: Files + Clone, S: Store>(
        &self,
        ground: &Ground<'_, F, S>,
        tape: &Tape<'_>,
    ) -> Result<Reply<'_>, Failure> {
        let untouched = || Ok(Reply::Pass(Outcome::Hooked(HookEvent::PostToolUse)));
        match self.tool() {
            Tool::Bash(input) => input.merged(ground).map_or_else(untouched, |pull| self.released(pull, ground, tape)),
            Tool::Edit(edited) | Tool::MultiEdit(edited) | Tool::Write(edited) => {
                let path = edited.file();
                let reread = ground.written(path).map(|typed| (typed, ground.reread(path, typed)));
                Ok(match reread {
                    Some((typed, Err(read))) => {
                        let misread = Misread { typed, path: ground.rendered(&ground.resolved(path)), read };
                        Reply::Block { reason: Shown::said(misread) }
                    }
                    Some((_, Ok(_))) | None => Reply::Pass(Outcome::Hooked(HookEvent::PostToolUse)),
                })
            }
        }
    }
}

impl fmt::Display for Misread {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Misread { typed, path, read } = self;
        write!(
            formatter,
            "{} does not read as {typed}, so the hooks that read it will fail: {read}\nFix {} until it reads.",
            path.inner().display(),
            path.inner().display()
        )
    }
}

impl Used {
    fn released<F: Files, S: Store>(
        &self,
        pull: PullNumber,
        ground: &Ground<'_, F, S>,
        tape: &Tape<'_>,
    ) -> Result<Reply<'static>, Failure> {
        let local = ground.local();
        let directory = ground.resolved(self.directory());
        let checkout = local.checkout.as_ref().map(|checkout| ground.resolved(checkout));
        let landing = match checkout {
            Some(repository) => Releasing { repository: &repository, pull, ground }.landing(tape)?,
            None => Landing::Unviewed(Holding::from(Held::NoCheckout)),
        };
        let escalated = landing.escalated(&ground.rendered(&directory), pull);
        let recorded = match &local.queue {
            Some(file) => ground.queue(file).and_then(|read| {
                let queue = escalated.iter().cloned().fold(landing.cleared(read.clone()), Queue::with);
                (queue != read).then(|| ground.queued(file, &queue)).transpose().map(|_written| ())
            }),
            None => escalated.first().map_or(Ok(()), |_escalated| Err(Failure::Unplaced)),
        };
        let woken = match landing {
            Landing::Merged { .. } => ground.store().read(Reporter::new(pull)).ignoring(Ignored::Unreported).flatten(),
            Landing::Unmerged | Landing::Unviewed(_) => None,
        };
        Ok(match (recorded, woken) {
            (Err(failure), _woken) => {
                let unqueued = escalated.into_iter().fold(Queue::default(), Queue::with);
                Reply::Block { reason: Shown::said(Unrecorded { pull, unqueued, failure }) }
            }
            (Ok(()), Some(agent)) => {
                Reply::Context { told: Shown::said(Woken { pull, agent }), outcome: landing.outcome() }
            }
            (Ok(()), None) => Reply::Pass(landing.outcome()),
        })
    }
}

impl fmt::Display for Unrecorded {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Unrecorded { pull, unqueued, failure } = self;
        write!(formatter, "The release of #{pull} could not be recorded in the queue: {failure}")?;
        match Toml::written(unqueued) {
            Ok(items) if !unqueued.items().is_empty() => {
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

impl Landing {
    fn escalated(&self, directory: &Given, pull: PullNumber) -> Vec<Item> {
        let held = |holding: &Holding| Item::kept(holding.worktree.as_ref().unwrap_or(directory), holding.held, pull);
        match self {
            Landing::Unmerged => Vec::new(),
            Landing::Unviewed(holding) => vec![held(holding)],
            Landing::Merged { released, installed } => {
                let kept = match released {
                    Ok(_released) => None,
                    Err(holding) => Some(held(holding)),
                };
                let uninstalled = match installed {
                    Ok(_settings) => None,
                    Err(unmade) => Some(Installing::new(pull).item(unmade)),
                };
                kept.into_iter().chain(uninstalled).collect()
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
            Landing::Merged { released: Ok(Released::Removed), installed: Ok(_settings) } => Outcome::Released,
            Landing::Merged { released: Ok(Released::Untouched), installed: Ok(_settings) } => Outcome::Installed,
        }
    }
}

impl<F: Files, S: Store> Releasing<'_, '_, F, S> {
    const QUICK: Timeout = Timeout::new(60);

    fn landing(&self, tape: &Tape<'_>) -> Result<Landing, Asked> {
        Ok(match Cut::settled(self.landed(tape))? {
            Ok(landed) => match landed.state() {
                PullState::Merged => Landing::Merged {
                    released: Cut::settled(self.released(tape, &landed))?,
                    installed: Installing::new(self.pull).installed(self.ground, tape)?,
                },
                PullState::Open | PullState::Closed => Landing::Unmerged,
            },
            Err(holding) => Landing::Unviewed(holding),
        })
    }

    fn landed(&self, tape: &Tape<'_>) -> Result<Landed, Cut<Holding>> {
        Hub::new(self.repository).read(tape, &PullLanded { pull: self.pull }, Holding::from(Held::Unviewed))
    }

    fn released(&self, tape: &Tape<'_>, landed: &Landed) -> Result<Released, Cut<Holding>> {
        self.checkout(tape, landed, self.repository)?
            .map_or(Ok(Released::Untouched), |found| self.freed(tape, landed, &found, self.repository))
    }

    fn checkout(&self, tape: &Tape<'_>, landed: &Landed, repository: &Place) -> Result<Option<Checkout>, Cut<Holding>> {
        let listing =
            tape.spoke(&WorktreeList, repository, Self::QUICK)?.map_err(|_unrun| Cut::from(Held::Unlisted))?;
        let listed = Listing::worktrees(&listing);
        Ok(Checkout::found(landed, listed.listed().iter().map(|worktree| Checkout::new(worktree, self.ground))))
    }

    fn freed(
        &self,
        tape: &Tape<'_>,
        landed: &Landed,
        checkout: &Checkout,
        repository: &Place,
    ) -> Result<Released, Cut<Holding>> {
        let worktree = self.ground.rendered(checkout.place());
        let held = |held: Held| Cut::Failed(Holding { held, worktree: Some(worktree.clone()) });
        let status =
            tape.spoke(&StatusShort, checkout.place(), Self::QUICK)?.map_err(|_unrun| held(Held::Unstatused))?;
        Changes::dirty(status).map_or(Ok(()), |_changed| Err(held(Held::Dirty)))?;
        let pushed = checkout.pushed(landed).ok_or_else(|| held(Held::Unpushed))?;
        let removed = tape.spoke(&WorktreeRemove::Here, pushed.place(), Self::QUICK)?;
        removed.as_ref().and_then(Ran::succeeded).ok_or_else(|| held(Held::Unremoved))?;
        tape.spoke(&BranchDelete { branch: landed.branch().clone() }, repository, Self::QUICK)?;
        Ok(Released::Removed)
    }
}

impl From<Held> for Holding {
    fn from(held: Held) -> Holding {
        Holding { held, worktree: None }
    }
}

impl From<Held> for Cut<Holding> {
    fn from(held: Held) -> Cut<Holding> {
        Cut::Failed(Holding::from(held))
    }
}
