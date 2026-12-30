mod boundary;
mod follow;

use console_ports::Shown;
use file_ports::Location;
use machine::{Boxed, Ended, Read, State};
use machine_derive::{Asking, Next};

use super::super::Ground;
use super::reply::Reply;
use crate::cli::failure::Failure;
use crate::cli::request::{Encoded, Locals, Typed};
use crate::{HookEvent, Outcome};
pub use boundary::Used;
use follow::{Pushes, Pushing, Respelled};

#[derive(Next, Debug)]
pub enum Using<'ground> {
    Pushing(Boxed<Pushing>),
    Rereading(Rereading<'ground>),
}

#[derive(json_derive::Ours, serde::Serialize, Debug)]
struct Misread {
    path: Location,
    typed: Typed,
    read: Shown,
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

impl State for Rereading<'_> {
    type Next = Ended<Result<Reply, Failure>>;

    fn next(self, RereadingAsks { local, edited }: Self::Answer) -> Ended<Result<Reply, Failure>> {
        let Rereading { locals, ground, path, .. } = self;
        let reread = edited.unwrap_or_else(|| local.clone());
        Ended::new(Ok(match ground.typed(&path, &locals.local(local)).map(|typed| (typed, typed.reread(reread))) {
            Some((typed, Err(read))) => {
                let misread =
                    Misread { path: ground.rendered(&ground.resolved(&path)), typed, read: Shown::said(read) };
                Reply::Block { reason: Encoded::lines([&misread]) }
            }
            Some((_, Ok(_))) | None => Reply::Pass(Outcome::Hooked(HookEvent::PostToolUse)),
        }))
    }
}
