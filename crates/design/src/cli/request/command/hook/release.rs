mod boundary;
mod follow;

use console_ports::Shown;
use file_ports::Text;
use gh_ports::PullNumber;
use machine::{Answerer, Boxed, Driven, Edge, Ended, Next, Played, Read, Refusal, Tape, steps};

use super::super::Ground;
use super::super::reconciling::{Located, Merges, Reconciled, Reconciling};
use super::reply::{Hook, Reply};
use crate::cli::failure::Failure;
use crate::cli::request::persistence::Persistence;
use crate::cli::request::{Encoded, Given, Kept, Local, Place, Reason, Typed};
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

#[derive(newtype::Ours, serde::Serialize, Debug)]
struct Unsettled {
    merged: PullNumber,
    failed: Option<Reason>,
}

#[derive(newtype::Ours, serde::Serialize, Debug)]
struct Misread {
    path: Given,
    typed: Typed,
    read: Reason,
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
        Ended(Ok(match reconciled {
            Ok(done) if done.refused().next().is_none() && done.installed().is_ok() => match done.said() {
                Some(told) => Reply::Context { told, outcome: Outcome::Released },
                None => Reply::Pass(Outcome::Released),
            },
            Ok(done) => Unsettled { merged: pull, failed: None }.blocked(&done.shown()),
            Err(failure) => Unsettled { merged: pull, failed: Some(Reason::of(&failure)) }.blocked(&Shown::said("")),
        }))
    }
}

impl Unsettled {
    fn blocked(&self, steps: &Shown) -> Reply<'static> {
        let told = Encoded::told(&Shown::said(Unsettled::TOLD), [self]);
        Reply::Block { reason: Shown::said(format!("{}\n{}", told.read(), steps.read())) }
    }

    const TOLD: &'static str = "The reconcile after merging the pull request below did not carry out its plan: \
         failed names why when it failed outright, otherwise the plan's steps follow, each with how it was carried.";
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
                let misread = Misread { path: ground.rendered(&ground.resolved(path)), typed, read: Reason::of(&read) };
                Reply::Block { reason: Encoded::lines([&misread]) }
            }
            Some((_, Ok(_))) | None => Reply::Pass(Outcome::Hooked(HookEvent::PostToolUse)),
        }))
    }

    #[asks(local: Read)]
    fn opening(merging: Merging<'ground>, pull: PullNumber, read: Result<Text, Refusal>) -> Pushing<Merging<'ground>> {
        Merging { merged: Some(Merged { pull, local: Local::heard(read) }), ..merging }.pushes()
    }
}
