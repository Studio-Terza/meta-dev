use std::convert::Infallible;
use std::fmt;

use file_ports::Location;
use json_ports::JsonFailure;
use machine::{Exhausted, Refusal, Unparsed, Write};

#[derive(Debug, thiserror::Error)]
pub(crate) enum Failure {
    #[error("usage: ci <report> <shard>...")]
    Usage,
    #[error("cannot read {}: {said}", .path.display())]
    Unreadable { path: Location, said: Refusal },
    #[error("cannot write {0}: {1}")]
    Unwritten(Write, Refusal),
    #[error("cannot read the outcomes in {}: {source}", .path.display())]
    Outcomes { path: Location, source: JsonFailure },
    #[error("cannot write the kill report: {0}")]
    Unserialized(JsonFailure),
    #[error("cannot write what a file holds as text: {0}")]
    Unspelled(#[from] fmt::Error),
    #[error(transparent)]
    Unanswered(#[from] Exhausted),
}

impl From<Unparsed<JsonFailure>> for Failure {
    fn from(unparsed: Unparsed<JsonFailure>) -> Failure {
        match unparsed {
            Unparsed::Refused { file, said } => Failure::Unreadable { path: file, said },
            Unparsed::Unread { file, said } => Failure::Outcomes { path: file, source: said },
        }
    }
}

impl From<Unparsed<Infallible>> for Failure {
    fn from(unparsed: Unparsed<Infallible>) -> Failure {
        match unparsed {
            Unparsed::Refused { file, said } => Failure::Unreadable { path: file, said },
            Unparsed::Unread { said, .. } => match said {},
        }
    }
}
