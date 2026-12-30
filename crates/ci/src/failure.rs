use std::convert::Infallible;
use std::fmt;
use std::time::TryFromFloatSecsError;

use file_ports::Location;
use github_ports::Unassignable;
use json_ports::JsonFailure;
use machine::{Exhausted, FileOf, Refusal, Unparsed};
use toml_ports::TomlFailure;

use crate::limits::Seconds;
use crate::mutants::Count;
use crate::named::{Filed, Program, Row, StageName};

#[derive(Debug, thiserror::Error)]
pub(crate) enum Failure {
    #[error(
        "usage: ci timed <limits> <stage> [--since <mark>] <program> [<argument>...]\n       ci mutants-plan <workspace> <diff> <changed> <base> <head> <unselected> <shards> <output>\n       ci mutants-sweep <workspace> <shards-held> <unselected> <shards> <output>\n       ci mutants-shard (gate | sweep) <shards> <shard> <unselected> <output>\n       ci kill-matrix <report> <shard>...\n       ci cone <base> <head> <changed> <output>\n       ci crate-budgets <limits> <metadata> <timings>\n       ci crate-tests <limits> <metadata> <artifacts> [<crate>...]"
    )]
    Usage,
    #[error("cannot read {}: {said}", .path.display())]
    Unreadable { path: Location, said: Refusal },
    #[error("cannot write {path}: {said}")]
    Unwritable { path: Filed, said: Refusal },
    #[error("cannot read the limits: {0}")]
    Limits(#[from] TomlFailure),
    #[error("the limits hold no stage named {0}")]
    Unlimited(StageName),
    #[error("a stage sits within {0}, which the limits do not hold")]
    Unknown(StageName),
    #[error("{0} sits within itself")]
    Looped(StageName),
    #[error("the stages within {0} block above its own block; a child's budget is a part of its parent's")]
    Overspent(StageName),
    #[error("a limit is not a number of seconds: {0}")]
    Seconds(#[from] TryFromFloatSecsError),
    #[error("{0} does not hold a start time in seconds since 1970, before now")]
    Unmarked(FileOf<Seconds>),
    #[error("cannot start {program}: {said}")]
    Unstarted { program: Program, said: Refusal },
    #[error("cannot read the mutants: {0}")]
    Mutants(#[from] JsonFailure),
    #[error("cannot read the planned shards: {0}")]
    Shards(JsonFailure),
    #[error("the plan holds no shard {0}")]
    Unplanned(Count),
    #[error("cannot read the outcomes in {}: {source}", .path.display())]
    Outcomes { path: Location, source: JsonFailure },
    #[error("cannot read the cargo metadata: {0}")]
    Metadata(JsonFailure),
    #[error("cannot read the cargo timings: {0}")]
    Timings(JsonFailure),
    #[error("cannot read the cargo artifacts: {0}")]
    Artifacts(JsonFailure),
    #[error("cannot write the kill report: {0}")]
    Unserialized(JsonFailure),
    #[error("cannot write what a file holds as text: {0}")]
    Unspelled(#[from] fmt::Error),
    #[error("cannot write a step output: {0}")]
    Unassigned(Unassignable),
    #[error("a numstat row is not added, deleted and path separated by tabs: {0}")]
    Numstat(Row),
    #[error(transparent)]
    Unanswered(#[from] Exhausted),
}

impl From<Infallible> for Failure {
    fn from(never: Infallible) -> Failure {
        match never {}
    }
}

impl<Unread> From<Unparsed<Unread>> for Failure
where
    Failure: From<Unread>,
{
    fn from(unparsed: Unparsed<Unread>) -> Failure {
        match unparsed {
            Unparsed::Refused { file, said } => Failure::Unreadable { path: file, said },
            Unparsed::Unread { said, .. } => Failure::from(said),
        }
    }
}
