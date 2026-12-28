mod boundary;
mod follow;

use console_ports::Shown;
use gh_ports::PullNumber;
use machine::{Both, Boxed, Edge, Ended, Read, Request, State};
use machine_derive::{Asking, Next};

use super::super::Ground;
use super::super::reconciling::{Located, Merges, Reconcile, Reconciled};
use super::reply::Reply;
use crate::cli::failure::Failure;
use crate::cli::request::persistence::Persistence;
use crate::cli::request::{Encoded, Given, Kept, Local, Place, Reason, Typed};
use crate::{HookEvent, Outcome};
use boundary::Tool;
pub use boundary::Used;
use follow::{Pushes, Pushing, Respelled};

#[derive(Next, Debug)]
pub enum Using<'ground> {
    Opening(Opening<'ground>),
    Pushing(Boxed<Pushing<Merging<'ground>>>),
    Rereading(Rereading<'ground>),
}

#[derive(Debug)]
pub struct Merging<'ground> {
    ground: &'ground Ground,
    merged: Option<Merged>,
}

#[derive(Debug)]
struct Merged {
    pull: PullNumber,
    local: Local,
}

#[derive(Next, Debug)]
pub enum Started {
    Ended(Ended<Result<Reply, Failure>>),
    Reconciling(Boxed<Located<Released>>),
}

#[derive(Debug)]
pub struct Released(PullNumber);

#[derive(json_derive::Ours, serde::Serialize, Debug)]
struct Unsettled {
    merged: PullNumber,
    failed: Option<Reason>,
}

#[derive(json_derive::Ours, serde::Serialize, Debug)]
struct Misread {
    path: Given,
    typed: Typed,
    read: Reason,
}

impl<'ground> Edge<&'ground Ground> for Used {
    type Next = Using<'ground>;

    fn take(self, ground: &'ground Ground) -> Using<'ground> {
        let local = Read(ground.kept(Kept::Local).file());
        match self.tool() {
            Tool::Bash(input) => {
                let places = input.pushed(ground, &ground.resolved(self.directory()));
                let Some(pull) = input.merged(ground) else {
                    let pushes = Pushes { places, then: Merging { ground, merged: None } };
                    return Using::Pushing(Boxed::new(pushes.take(Respelled::default())));
                };
                Using::Opening(Opening { local, places, ground, pull })
            }
            Tool::Edit(edited) | Tool::MultiEdit(edited) | Tool::Write(edited) => {
                let path = edited.file().clone();
                let other = Some(ground.resolved(&path)).filter(|file| *file != ground.kept(Kept::Local));
                Using::Rereading(Rereading { local, edited: other.map(|file| Read(file.file())), ground, path })
            }
        }
    }
}

impl Edge<Respelled> for Merging<'_> {
    type Next = Started;

    fn take(self, Respelled(pulls): Respelled) -> Started {
        let Merging { ground, merged } = self;
        let pushed = pulls.first().map_or(Outcome::Hooked(HookEvent::PostToolUse), |_pull| Outcome::Respelled);
        let Some(Merged { pull, local }) = merged else { return Started::Ended(Ended(Ok(Reply::Pass(pushed)))) };
        let (persistence, merges) = (Persistence::File, Merges::Withheld);
        let reconcile = Reconcile { local, persistence, merges, then: Released(pull) };
        Started::Reconciling(Boxed::new(reconcile.take(ground)))
    }
}

impl Edge<Result<Reconciled, Failure>> for Released {
    type Next = Ended<Result<Reply, Failure>>;

    fn take(self, reconciled: Result<Reconciled, Failure>) -> Ended<Result<Reply, Failure>> {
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
    fn blocked(&self, steps: &Shown) -> Reply {
        let told = Encoded::told(&Shown::said(Unsettled::TOLD), [self]);
        Reply::Block { reason: Shown::said(format!("{}\n{}", told.read(), steps.read())) }
    }

    const TOLD: &'static str = "The reconcile after merging the pull request below did not carry out its plan: \
         failed names why when it failed outright, otherwise the plan's steps follow, each with how it was carried.";
}

#[derive(Asking, Debug)]
pub struct Rereading<'ground> {
    #[asks]
    local: Read,
    #[asks]
    edited: Option<Read>,
    ground: &'ground Ground,
    path: Given,
}

#[derive(Asking, Debug)]
pub struct Opening<'ground> {
    #[asks]
    local: Read,
    places: Vec<Place>,
    ground: &'ground Ground,
    pull: PullNumber,
}

impl State for Rereading<'_> {
    type Next = Ended<Result<Reply, Failure>>;

    fn next(self, Both(local, edited): <Self::Asks as Request>::Answer) -> Ended<Result<Reply, Failure>> {
        let Rereading { ground, path, .. } = self;
        let reread = edited.unwrap_or_else(|| local.clone());
        Ended(Ok(match ground.typed(&path, &Local::heard(local)).map(|typed| (typed, typed.reread(reread))) {
            Some((typed, Err(read))) => {
                let misread =
                    Misread { path: ground.rendered(&ground.resolved(&path)), typed, read: Reason::of(&read) };
                Reply::Block { reason: Encoded::lines([&misread]) }
            }
            Some((_, Ok(_))) | None => Reply::Pass(Outcome::Hooked(HookEvent::PostToolUse)),
        }))
    }
}

impl<'ground> State for Opening<'ground> {
    type Next = Pushing<Merging<'ground>>;

    fn next(self, read: <Self::Asks as Request>::Answer) -> Pushing<Merging<'ground>> {
        let Opening { places, ground, pull, .. } = self;
        let merged = Some(Merged { pull, local: Local::heard(read) });
        Pushes { places, then: Merging { ground, merged } }.take(Respelled::default())
    }
}
