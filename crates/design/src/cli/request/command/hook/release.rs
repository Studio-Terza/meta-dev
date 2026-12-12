mod boundary;
mod follow;

use console_ports::Shown;
use file_ports::Text;
use gh_ports::PullNumber;
use machine::{Answerer, Boxed, Driven, Edge, Ended, Next, Played, Read, Refusal, State, Tape};

use super::super::Ground;
use super::super::reconciling::{Located, Merges, Reconciled, Reconciling};
use super::reply::{Hook, Reply};
use crate::cli::failure::Failure;
use crate::cli::request::persistence::Persistence;
use crate::cli::request::{Encoded, Given, Kept, Local, Place, Reason, Typed, Unread};
use crate::{HookEvent, Outcome};
use boundary::Tool;
pub use boundary::{Checkout, Used};
use follow::{Pushes, Pushing, Respelled};

#[derive(Edge, Debug)]
#[edge(on = Respelled, to = Started, by = Merging::merged)]
struct Merging<'ground> {
    pushed: Vec<Place>,
    ground: &'ground Ground,
    merged: Option<Merged>,
}

#[derive(Debug)]
struct Merged {
    pull: PullNumber,
    local: Result<Local, Failure>,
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
        ground: &'hook Ground,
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
        let read = match local {
            Ok(read) => read,
            Err(failure) => return Started::Ended(Released(pull).told(Err(failure))),
        };
        let located = Reconciling::located(ground, read, Persistence::File, Merges::Withheld, Released(pull));
        Started::Reconciling(Boxed::new(located))
    }
}

impl Released {
    fn told(self, reconciled: Result<Reconciled, Failure>) -> Ended<Result<Reply<'static>, Failure>> {
        let Released(pull) = self;
        Ended(Ok(match reconciled {
            Ok(done) if done.completed().is_ok() && done.installed().is_ok() => match done.said() {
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

#[derive(State, Debug)]
#[state(Next = Ended<Result<Reply<'static>, Failure>>, by = Merging::rereading)]
struct Rereading<'ground> {
    #[asks]
    local: Read,
    #[asks]
    edited: Option<Read>,
    ground: &'ground Ground,
    path: Given,
}

#[derive(State, Debug)]
#[state(Next = Pushing<Merging<'ground>>, by = Merging::opening)]
struct Opening<'ground> {
    #[asks]
    local: Read,
    merging: Merging<'ground>,
    pull: PullNumber,
}

impl<'ground> Merging<'ground> {
    fn rereading(
        state: Rereading<'ground>,
        local: Result<Text, Refusal>,
        edited: Option<Result<Text, Refusal>>,
    ) -> Ended<Result<Reply<'static>, Failure>> {
        let Rereading { ground, path, .. } = state;
        let reread = edited.unwrap_or_else(|| local.clone());
        let shown = ground.rendered(&ground.resolved(&path));
        let read = match Local::heard(local) {
            Ok(configured) => ground.typed(&path, &configured).map(|typed| (typed, typed.reread(reread))),
            Err(_unconfigured) => match ground.typed(&path, &Local::default()) {
                Some(typed) => Some((typed, typed.reread(reread))),
                None => Some((Typed::Local, Err(Unread::Unconfigured))),
            },
        };
        Ended(Ok(match read {
            Some((typed, Err(unread))) => {
                let misread = Misread { path: shown, typed, read: Reason::of(&unread) };
                Reply::Block { reason: Encoded::lines([&misread]) }
            }
            Some((_typed, Ok(_reread))) => Reply::Pass(Outcome::Hooked(HookEvent::PostToolUse)),
            None => Reply::Pass(Outcome::Hooked(HookEvent::PostToolUse)),
        }))
    }

    fn opening(state: Opening<'ground>, read: Result<Text, Refusal>) -> Pushing<Merging<'ground>> {
        let Opening { merging, pull, .. } = state;
        Merging { merged: Some(Merged { pull, local: Local::heard(read) }), ..merging }.pushes()
    }
}
