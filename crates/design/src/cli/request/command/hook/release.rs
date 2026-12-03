mod boundary;
mod follow;

use std::fmt;

use console_ports::Shown;
use file_ports::Text;
use gh_ports::PullNumber;
use machine::{Answerer, Boxed, Driven, Edge, Ended, Next, Played, Read, Refusal, Tape, steps};
use newtype::Wrapping;

use super::super::Ground;
use super::super::reconciling::{Located, Merges, Reconciled, Reconciling};
use super::reply::{Hook, Reply};
use crate::cli::failure::Failure;
use crate::cli::request::persistence::Persistence;
use crate::cli::request::{Given, Kept, Local, Place, Typed, Unread};
use crate::{HookEvent, Outcome};
use boundary::Tool;
pub use boundary::{Checkout, Used};
use follow::{Pushes, Pushing, Respelled};

#[derive(Edge, Debug)]
#[edge(on = Respelled, to = Started, by = Merging::merged)]
struct Merging<'ground> {
    pushed: Vec<Place>,
    ground: &'ground Ground<'ground>,
    merged: Option<Merged>,
}

#[derive(Debug)]
struct Merged {
    pull: PullNumber,
    local: Local,
}

#[derive(Next, Debug)]
enum Started {
    Ended(Ended<Result<Reply<'static>, Failure>>),
    Reconciling(Boxed<Located<Released>>),
}

#[derive(Edge, Debug)]
#[edge(on = Result<Reconciled, Failure>, to = Ended<Result<Reply<'static>, Failure>>, by = Released::told)]
struct Released(PullNumber);

#[derive(Debug)]
struct Unsettled {
    pull: PullNumber,
    reconciled: Result<Reconciled, Failure>,
}

#[derive(Debug)]
struct Misread {
    typed: Typed,
    path: Given,
    read: Unread,
}

impl Hook for Used {
    fn answered<'hook, A: Answerer>(
        &'hook self,
        ground: &'hook Ground<'hook>,
        tape: Tape<A>,
    ) -> Played<Result<Reply<'hook>, Failure>> {
        let local = Read(ground.kept(Kept::Local).file());
        match self.tool() {
            Tool::Bash(input) => {
                let pushed = input.pushed(ground, &ground.resolved(self.directory()));
                let merging = Merging { pushed, ground, merged: None };
                match input.merged(ground) {
                    Some(pull) => Opening { local, merging, pull }.driven(tape),
                    None => merging.pushes().driven(tape),
                }
            }
            Tool::Edit(edited) | Tool::MultiEdit(edited) | Tool::Write(edited) => {
                let path = edited.file().clone();
                let other = Some(ground.resolved(&path)).filter(|file| *file != ground.kept(Kept::Local));
                Rereading { local, edited: other.map(|file| Read(file.file())), ground, path }.driven(tape)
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

impl<'ground> Merging<'ground> {
    fn pushes(self) -> Pushing<Merging<'ground>> {
        let pushed = self.pushed.clone();
        Pushes::begun(pushed, self)
    }

    fn merged(self, respelled: Respelled) -> Started {
        let Merging { ground, merged, .. } = self;
        let Respelled(pulls) = respelled;
        let pushed = pulls.first().map_or(Outcome::Hooked(HookEvent::PostToolUse), |_pull| Outcome::Respelled);
        let Some(Merged { pull, local }) = merged else { return Started::Ended(Ended(Ok(Reply::Pass(pushed)))) };
        let located = Reconciling::located(ground, local, Persistence::File, Merges::Withheld, Released(pull));
        Started::Reconciling(Boxed::new(located))
    }
}

impl Released {
    fn told(self, reconciled: Result<Reconciled, Failure>) -> Ended<Result<Reply<'static>, Failure>> {
        let Released(pull) = self;
        let settled = match &reconciled {
            Ok(done) if done.refused().next().is_none() && done.installed().is_ok() => Some(done.said()),
            Ok(_) | Err(_) => None,
        };
        Ended(Ok(match settled {
            Some(Some(told)) => Reply::Context { told, outcome: Outcome::Released },
            Some(None) => Reply::Pass(Outcome::Released),
            None => Reply::Block { reason: Shown::said(Unsettled { pull, reconciled }) },
        }))
    }
}

impl fmt::Display for Unsettled {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Unsettled { pull, reconciled } = self;
        match reconciled {
            Ok(done) => write!(formatter, "The reconcile after merging #{pull} did not carry out its plan:\n{done}"),
            Err(failure) => write!(formatter, "The reconcile after merging #{pull} failed: {failure}"),
        }
    }
}

#[steps]
impl<'ground> Merging<'ground> {
    #[asks(local: Read, edited: Option<Read>)]
    fn rereading(
        ground: &'ground Ground<'ground>,
        path: &Given,
        local: Result<Text, Refusal>,
        edited: Option<Result<Text, Refusal>>,
    ) -> Ended<Result<Reply<'static>, Failure>> {
        let reread = edited.unwrap_or_else(|| local.clone());
        Ended(Ok(match ground.typed(path, &Local::heard(local)).map(|typed| (typed, typed.reread(reread))) {
            Some((typed, Err(read))) => {
                let misread = Misread { typed, path: ground.rendered(&ground.resolved(path)), read };
                Reply::Block { reason: Shown::said(misread) }
            }
            Some((_, Ok(_))) | None => Reply::Pass(Outcome::Hooked(HookEvent::PostToolUse)),
        }))
    }

    #[asks(local: Read)]
    fn opening(merging: Merging<'ground>, pull: PullNumber, read: Result<Text, Refusal>) -> Pushing<Merging<'ground>> {
        Merging { merged: Some(Merged { pull, local: Local::heard(read) }), ..merging }.pushes()
    }
}
