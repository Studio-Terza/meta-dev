mod boundary;
mod install;

use std::fmt;
use std::path::{Path, PathBuf};

use design_messages::{AgentId, PullNumber, Reporter};
use dispatch_ports::Ran;
use file_ports::Files;
use grammar::git::Worktrees;
use invariants::Ignoring;
use newtype::Wrapping;
use store_ports::Store;
use timer_ports::Timeout;
use toml_ports::Toml;

use super::super::Ground;
use super::super::crew::{Asked, Cut, Tape};
use super::reply::{Hook, Reply};
use super::subagent::Hub;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Held, Item, Local, Queue, Typed, Unread};
use crate::{HookEvent, Outcome};
use boundary::Tool;
pub use boundary::Used;
use boundary::{Checkout, Landed, State};
use install::{Installed, Installing, Unmade};

#[derive(Debug)]
struct Releasing<'used, 'run, F: Files, S: Store> {
    directory: &'used Path,
    repository: Option<PathBuf>,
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
    path: PathBuf,
    read: Unread,
}

#[derive(Debug)]
struct Holding {
    held: Held,
    worktree: Option<PathBuf>,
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
                let path = ground.resolved(edited.as_ref());
                let reread = ground.written(&path).map(|typed| (typed, ground.reread(&path, typed)));
                Ok(match reread {
                    Some((typed, Err(read))) => {
                        let misread = Misread { typed, path: ground.rendered(&path).to_path_buf(), read };
                        Reply::Block { reason: misread.to_string() }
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
            path.display(),
            path.display()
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
        let repository = local.checkout.as_ref().map(|checkout| ground.resolved(checkout.as_ref()));
        let releasing = Releasing { directory: &directory, repository, pull, ground };
        let landing = match Cut::settled(releasing.landed(tape, &local))? {
            Ok(landed) => match landed.state() {
                State::Merged => Landing::Merged {
                    released: Cut::settled(releasing.released(tape, &landed))?,
                    installed: Installing::new(pull).installed(ground, tape)?,
                },
                State::Open | State::Closed => Landing::Unmerged,
            },
            Err(holding) => Landing::Unviewed(holding),
        };
        let escalated = landing.escalated(ground.rendered(&directory), pull);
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
                Reply::Block { reason: Unrecorded { pull, unqueued, failure }.to_string() }
            }
            (Ok(()), Some(agent)) => {
                Reply::Context { told: Woken { pull, agent }.to_string(), outcome: landing.outcome() }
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
    fn escalated(&self, directory: &Path, pull: PullNumber) -> Vec<Item> {
        let held = |holding: &Holding| {
            let worktree = holding.worktree.clone().unwrap_or_else(|| directory.to_path_buf());
            Item::kept(worktree, holding.held, pull.into_inner())
        };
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
    const PROGRAM: &'static str = "git";
    const QUICK: Timeout = Timeout::new(60);
    const HERE: &'static str = ".";

    fn landed(&self, tape: &Tape<'_>, local: &Local) -> Result<Landed, Cut<Holding>> {
        let repository = local.repository.as_ref().ok_or(Cut::from(Held::NoRepository))?;
        let hub = Hub::new(self.directory, repository);
        hub.viewed(tape, self.pull, "state,headRefName,headRefOid", Holding::from(Held::Unviewed))
    }

    fn released(&self, tape: &Tape<'_>, landed: &Landed) -> Result<Released, Cut<Holding>> {
        let repository = self.repository.as_deref().ok_or(Cut::from(Held::Unplaced))?;
        self.checkout(tape, landed, repository)?
            .map_or(Ok(Released::Untouched), |found| self.freed(tape, landed, &found, repository))
    }

    fn checkout(&self, tape: &Tape<'_>, landed: &Landed, repository: &Path) -> Result<Option<Checkout>, Cut<Holding>> {
        let ran = Self::git(tape, &["worktree", "list", "--porcelain"], repository)?;
        let printed = ran.as_ref().and_then(Ran::succeeded).ok_or(Cut::from(Held::Unlisted))?;
        let listed = Worktrees::from(printed.as_ref());
        Ok(landed.found(listed.listed().iter().map(|worktree| Checkout::new(worktree, self.ground))))
    }

    fn freed(
        &self,
        tape: &Tape<'_>,
        landed: &Landed,
        checkout: &Checkout,
        repository: &Path,
    ) -> Result<Released, Cut<Holding>> {
        let worktree = self.ground.rendered(checkout.as_ref());
        let held = |held: Held| Cut::Failed(Holding { held, worktree: Some(worktree.to_path_buf()) });
        let status = Self::git(tape, &["status", "--short"], checkout.as_ref())?;
        let printed = status.as_ref().and_then(Ran::succeeded).ok_or_else(|| held(Held::Unstatused))?;
        Some(printed).filter(|clean| clean.as_ref().is_empty()).ok_or_else(|| held(Held::Dirty))?;
        let pushed = landed.pushed(checkout).ok_or_else(|| held(Held::Unpushed))?;
        let removed = Self::git(tape, &["worktree", "remove", Self::HERE], pushed.as_ref())?;
        removed.as_ref().and_then(Ran::succeeded).ok_or_else(|| held(Held::Unremoved))?;
        let branch = landed.branch().to_string();
        Self::git(tape, &["branch", "-D", &branch], repository)?;
        Ok(Released::Removed)
    }

    fn git(tape: &Tape<'_>, arguments: &[&str], directory: &Path) -> Result<Option<Ran>, Asked> {
        tape.spoke(Self::PROGRAM, arguments, directory, Self::QUICK)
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
