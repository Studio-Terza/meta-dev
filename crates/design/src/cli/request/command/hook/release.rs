mod boundary;
mod follow;

use console_ports::Shown;
use file_ports::Location;
use gh_ports::PullNumber;
use machine::{Boxed, Edge, Ended, Read, State};
use machine_derive::{Asking, Next};

use super::super::Ground;
use super::super::reconciling::{Located, Pass, Reconcile, Reconciled};
use super::reply::Reply;
use crate::cli::failure::Failure;
use crate::cli::request::{Encoded, Local, Locals, Reason, Typed};
use crate::{HookEvent, Outcome};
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
    path: Location,
    typed: Typed,
    read: Reason,
}

impl Edge<Respelled> for Merging<'_> {
    type Next = Started;

    fn take(self, respelled: Respelled) -> Started {
        let Merging { ground, merged } = self;
        let Some(Merged { pull, local }) = merged else {
            return Started::Ended(Ended::new(Ok(Reply::Pass(respelled.outcome()))));
        };
        let reconcile = Reconcile::new(local, Pass::Unmerged, Released(pull));
        Started::Reconciling(Boxed::new(reconcile.take(ground)))
    }
}

impl Edge<Result<Reconciled, Failure>> for Released {
    type Next = Ended<Result<Reply, Failure>>;

    fn take(self, reconciled: Result<Reconciled, Failure>) -> Ended<Result<Reply, Failure>> {
        let Released(pull) = self;
        Ended::new(Ok(match reconciled {
            Ok(done) if done.completed().is_ok() => match done.said() {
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
    locals: Locals,
    ground: &'ground Ground,
    path: Location,
}

#[derive(Asking, Debug)]
pub struct Opening<'ground> {
    #[asks]
    local: Locals,
    places: Vec<Location>,
    ground: &'ground Ground,
    pull: PullNumber,
}

impl State for Rereading<'_> {
    type Next = Ended<Result<Reply, Failure>>;

    fn next(self, RereadingAsks { local, edited }: Self::Answer) -> Ended<Result<Reply, Failure>> {
        let Rereading { locals, ground, path, .. } = self;
        let reread = edited.unwrap_or_else(|| local.clone());
        Ended::new(Ok(match ground.typed(&path, &locals.local(local)).map(|typed| (typed, typed.reread(reread))) {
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

    fn next(self, local: Self::Answer) -> Pushing<Merging<'ground>> {
        let Opening { places, ground, pull, .. } = self;
        let merged = Some(Merged { pull, local });
        Pushes::new(places, Merging { ground, merged }).take(Respelled::default())
    }
}
