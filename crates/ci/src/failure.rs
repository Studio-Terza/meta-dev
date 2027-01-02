use std::fmt;

use json_ports::JsonFailure;
use machine::Refusal;

#[derive(Debug, thiserror::Error)]
pub enum Failure {
    #[error("usage: ci <report> <shard>...")]
    Usage,
    #[error("cannot read or write {0}")]
    Refused(#[from] Refusal),
    #[error("cannot write the kill report: {0}")]
    Unserialized(#[from] JsonFailure),
    #[error("cannot write what a file holds as text: {0}")]
    Unspelled(#[from] fmt::Error),
}
