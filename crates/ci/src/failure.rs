use std::path::PathBuf;
use std::time::TryFromFloatSecsError;

use json_ports::JsonFailure;
use machine::Refusal;
use toml_ports::TomlFailure;

#[derive(Debug, thiserror::Error)]
pub(crate) enum Failure {
    #[error(
        "usage: ci timed <limits> <stage> [--since <mark>] <program> [<argument>...]\n       ci mutants-plan <workspace> <diff> <changed> <kill-report> <unselected> <output>\n       ci kill-matrix <report> <shard>..."
    )]
    Usage,
    #[error("cannot read {}: {said}", path.display())]
    Unreadable { path: PathBuf, said: Refusal },
    #[error("cannot write {}: {said}", path.display())]
    Unwritable { path: PathBuf, said: Refusal },
    #[error("cannot read the limits: {0}")]
    Limits(#[from] TomlFailure),
    #[error("the limits hold no stage named {0}")]
    Unlimited(String),
    #[error("a stage sits within {0}, which the limits do not hold")]
    Unknown(String),
    #[error("{0} sits within itself")]
    Looped(String),
    #[error("the stages within {0} block above its own block; a child's budget is a part of its parent's")]
    Overspent(String),
    #[error("a limit is not a number of seconds: {0}")]
    Seconds(#[from] TryFromFloatSecsError),
    #[error("{} does not hold a start time in seconds since 1970, before now", .0.display())]
    Unmarked(PathBuf),
    #[error("cannot start {program}: {said}")]
    Unstarted { program: String, said: Refusal },
    #[error("cannot read the mutants: {0}")]
    Mutants(#[from] JsonFailure),
    #[error("cannot read the outcomes in {}: {source}", path.display())]
    Outcomes { path: PathBuf, source: JsonFailure },
    #[error("cannot write the kill report: {0}")]
    Unserialized(JsonFailure),
    #[error("a numstat row is not added, deleted and path separated by tabs: {0}")]
    Numstat(String),
    #[error("no answer is recorded for the call it made next")]
    Unanswered,
}
