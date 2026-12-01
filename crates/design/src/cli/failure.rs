use std::ffi::OsString;
use std::io;
use std::path::PathBuf;

use file_ports::FileFailure;
use json_ports::JsonFailure;
use port_core::{ReleaseFailures, Snapshot};
use store_ports::{Busy, StoreFailure, Unlock};
use toml_ports::TomlFailure;
use transcript_ports::ReadFailure;

use super::request::Asked;
use crate::Outcome;

#[derive(Debug, thiserror::Error)]
pub enum Failure {
    #[error(
        "usage: design [--workspace <dir>] [--harness <dir>] (ingest [--dry-run] | hook (stop | subagent-stop | pre-tool-use | post-tool-use | --install) | wait (--until <RFC 3339 time> | --for <span such as 1h30m>)) | design lint [--timings] [<root>...]"
    )]
    Usage,
    #[error("the environment does not name {0:?}")]
    Unset(OsString),
    #[error("the workspace path {0:?} is not text")]
    Unreadable(PathBuf),
    #[error("cannot reach the transcripts: {0}")]
    Files(#[from] FileFailure),
    #[error("cannot read the transcripts: {0}")]
    Read(#[from] ReadFailure),
    #[error("the design store lock was refused: {0}")]
    Busy(#[from] Busy),
    #[error("the design store failed: {0}")]
    Store(#[from] StoreFailure),
    #[error("cannot release the design store lock: {0}")]
    Unlock(#[from] Unlock),
    #[error("cannot hear the hook input: {0}")]
    Deaf(#[source] io::Error),
    #[error("cannot read the hook input: {0}")]
    Unheard(#[source] JsonFailure),
    #[error("cannot write the queue: {0}")]
    Unqueued(#[source] FileFailure),
    #[error("cannot write the queue: the workspace local.toml names no queue path")]
    Unplaced,
    #[error("the queue does not read as its typed TOML, so it is left as it is: {0}")]
    Unparsed(#[source] TomlFailure),
    #[error("cannot render the queue as TOML: {0}")]
    Unwritten(#[source] TomlFailure),
    #[error("cannot read the user id that names the harness folder")]
    Unidentified,
    #[error("cannot render the hook settings: {0}")]
    Render(#[source] JsonFailure),
    #[error("the workspace settings do not read as JSON, so they are left as they are: {0}")]
    Unsettled(#[source] JsonFailure),
    #[error("cannot read or write the workspace settings: {0}")]
    Unsaved(#[source] FileFailure),
    #[error("no answer is recorded for the call it made next")]
    Unanswered,
    #[error("a resource was not released cleanly: {0}")]
    Released(#[from] ReleaseFailures),
    #[error("{command}; on the way out, a resource was not released cleanly either: {released}")]
    Unreleased { command: Box<Failure>, released: ReleaseFailures },
}

impl From<Asked> for Failure {
    fn from(_asked: Asked) -> Failure {
        Failure::Unanswered
    }
}

impl Failure {
    pub fn settled(
        outcome: Result<Outcome, Failure>,
        released: Result<Snapshot, ReleaseFailures>,
    ) -> Result<Outcome, Failure> {
        match released {
            Ok(_snapshot) => outcome,
            Err(failures) => Err(Failure::unreleased(outcome, failures)),
        }
    }

    fn unreleased(outcome: Result<Outcome, Failure>, failures: ReleaseFailures) -> Failure {
        match outcome {
            Ok(_done) => Failure::Released(failures),
            Err(command) => Failure::Unreleased { command: Box::new(command), released: failures },
        }
    }
}
