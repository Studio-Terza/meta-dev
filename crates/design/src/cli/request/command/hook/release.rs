use console_ports::Shown;
use file_ports::Location;
use machine::{Edge, Ended, Read, State};
use machine_derive::Asking;

use super::super::Ground;
use super::reply::Reply;
use crate::cli::failure::Failure;
use crate::cli::request::{Encoded, Kept, Locals, Typed};
use crate::{HookEvent, Outcome};

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
pub struct Used {
    tool_input: Edited,
}

#[derive(Debug, serde::Deserialize)]
struct Edited {
    file_path: Location,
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

impl<'ground> Edge<&'ground Ground> for Used {
    type Next = Rereading<'ground>;

    fn take(self, ground: &'ground Ground) -> Rereading<'ground> {
        let path = self.tool_input.file_path;
        let kept = ground.kept(Kept::Local);
        let edited = Some(ground.resolved(&path)).filter(|file| *file != kept).map(Read::new);
        Rereading { local: Read::new(kept), edited, locals: ground.locals(), ground, path }
    }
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
