use console_ports::Shown;
use file_ports::{Location, Root};
use json_derive::{Foreign, Ours};
use machine::{Answerer, Driven, Ended, Played, Read, State, Tape};
use machine_derive::Asking;

use crate::typed::{Configured, Typed};

#[derive(Foreign, Debug, serde::Deserialize)]
pub struct Edit {
    tool_input: Edited,
}

#[derive(Debug, serde::Deserialize)]
struct Edited {
    file_path: Location,
}

#[derive(Ours, serde::Serialize, Debug)]
pub struct Misread {
    path: Location,
    typed: Typed,
    read: Shown,
}

#[derive(Asking, Debug)]
struct Rereading {
    #[asks]
    configured: Read,
    #[asks]
    edited: Read,
    local: Location,
    file: Location,
    home: Root,
}

impl Edit {
    #[must_use]
    pub fn answered<A: Answerer>(self, home: Root, local: Location, tape: Tape<'_, A>) -> Played<Option<Misread>> {
        let file = home.joined(&self.tool_input.file_path);
        let (configured, edited) = (Read::new(local.clone()), Read::new(file.clone()));
        Rereading { configured, edited, local, file, home }.driven(tape)
    }
}

impl State for Rereading {
    type Next = Ended<Option<Misread>>;

    fn next(self, RereadingAsks { configured, edited }: Self::Answer) -> Ended<Option<Misread>> {
        let Rereading { local, file, home, .. } = self;
        let typed = if file == local { Some(Typed::Local) } else { Configured::read(configured).typed(&home, &file) };
        Ended::new(match typed.map(|kind| (kind, kind.reread(edited))) {
            Some((kind, Err(unread))) => {
                Some(Misread { path: home.relative(&file), typed: kind, read: Shown::said(unread) })
            }
            Some((_, Ok(_))) | None => None,
        })
    }
}
