use std::io;
use std::time::TryFromFloatSecsError;

use dispatch_ports::DispatchFailure;
use file_ports::FileFailure;
use json_ports::JsonFailure;
use toml_ports::TomlFailure;

use crate::named::{File, Program, Row, StageName};

#[derive(Debug, thiserror::Error)]
pub(crate) enum Failure {
    #[error(
        "usage: ci timed <limits> <stage> [--since <mark>] <program> [<argument>...]\n       ci mutants-plan <workspace> <diff> <changed> <kill-report> <unselected> <output>\n       ci kill-matrix <report> <shard>..."
    )]
    Usage,
    #[error("cannot read {path}: {source}")]
    Unreadable { path: File, source: FileFailure },
    #[error("cannot write {path}: {source}")]
    Unwritable { path: File, source: FileFailure },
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
    Unmarked(File),
    #[error("cannot start {program}: {source}")]
    Unstarted { program: Program, source: io::Error },
    #[error("{0}")]
    Dispatched(DispatchFailure),
    #[error("cannot read the mutants: {0}")]
    Mutants(#[from] JsonFailure),
    #[error("cannot read the outcomes in {path}: {source}")]
    Outcomes { path: File, source: JsonFailure },
    #[error("cannot write the kill report: {0}")]
    Unserialized(JsonFailure),
    #[error("a numstat row is not added, deleted and path separated by tabs: {0}")]
    Numstat(Row),
}
