use std::io;

use design_ports::Unlisted;
use json_ports::JsonFailure;
use machine::{Exhausted, Refusal};
use timer_ports::{Seconds, Timeout};

#[derive(Debug, thiserror::Error)]
pub enum Failure {
    #[error(
        "usage: design [--workspace <dir>] [--harness <dir>] (recall [--check] | hook (stop | pre-tool-use | post-tool-use | --install) | session --for <span such as 1h30m> --brief <file appended to the system prompt> (--fresh | --resume) <session id> <what to do> | worktrees <checkout>) | design lint [--record-queries] [<root>]"
    )]
    Usage,
    #[error("the environment does not name \"HOME\"")]
    Homeless,
    #[error("the environment does not name \"PWD\"")]
    Unwhere,
    #[error("the workspace path is not text")]
    Unreadable,
    #[error("cannot hear the hook input: {0}")]
    Deaf(#[source] io::Error),
    #[error("cannot read the hook input: {0}")]
    Unheard(#[source] JsonFailure),
    #[error("cannot read the user id that names the harness folder")]
    Unidentified,
    #[error("cannot render the hook settings: {0}")]
    Render(#[source] JsonFailure),
    #[error("the workspace settings do not read as JSON, so they are left as they are: {0}")]
    Unsettled(#[source] JsonFailure),
    #[error("cannot read or write the workspace settings: {0}")]
    Unsaved(#[source] Refusal),
    #[error("the environment does not name \"PATH\", so the launch agents could not find their programs")]
    Pathless,
    #[error("cannot render a launch agent: {0}")]
    Unlisted(#[source] Unlisted),
    #[error("launchctl did not load every launch agent")]
    Unlaunched,
    #[error(transparent)]
    Unanswered(#[from] Exhausted),
    #[error("the workspace local.toml names no checkout and repository for the launch agents")]
    Uncheckedout,
    #[error(
        "the session ran past the cap of {} seconds it was spawned with and was stopped; read where it got to from git and gh", Seconds::from(*.0)
    )]
    Capped(Timeout),
    #[error("the session could not be started, or ended without finishing its turn")]
    Unspawned,
    #[error(transparent)]
    Unremembered(#[from] remember::Failure),
}
