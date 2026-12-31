use std::io;

use design_ports::Unlisted;
use json_ports::JsonFailure;
use machine::{Exhausted, Refusal};
use timer_ports::{Seconds, Timeout};
use toml_ports::TomlFailure;

use file_ports::Location;

use super::count::{Axis, Permille};

#[derive(Debug, thiserror::Error)]
pub enum Failure {
    #[error(
        "usage: design [--workspace <dir>] [--harness <dir>] (ledger [--day <YYYY-MM-DD>] | recall [--check] | hook (stop | pre-tool-use | post-tool-use | --install) | findings <file> | wait (--until <RFC 3339 time> | --for <span such as 1h30m> [--log <file the job writes>]) | session --for <span such as 1h30m> --brief <file appended to the system prompt> (--fresh | --resume) <session id> <what to do> | worktrees <checkout>) | design lint [--timings] [<root>...]"
    )]
    Usage,
    #[error("the config design was built with does not read as its typed TOML: {0}")]
    Unconfigured(#[source] TomlFailure),
    #[error("the environment does not name \"HOME\"")]
    Homeless,
    #[error("the environment does not name \"PWD\"")]
    Unwhere,
    #[error("the workspace path is not text")]
    Unreadable,
    #[error("cannot reach the transcripts or the design store: {0}")]
    Refused(#[source] Refusal),
    #[error("cannot hear the hook input: {0}")]
    Deaf(#[source] io::Error),
    #[error("cannot read the hook input: {0}")]
    Unheard(#[source] JsonFailure),
    #[error("cannot read the findings file: {0}")]
    Unfound(#[source] Refusal),
    #[error(
        "the findings file is refused: every field is typed, so a findings file reads as a verdict and findings, each \
         with a kind, the workspace paths and line ranges it is at, and at most a count, a commit, a message id and \
         a spec detail: {0}"
    )]
    Unfindable(#[source] TomlFailure),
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
    #[error("unclassified by {axis}: {measured} per mille, over the budget of {at_most}")]
    Unclassified { axis: Axis, measured: Permille, at_most: Permille },
    #[error(
        "nothing has written {} for twenty minutes, so the job this wait watches is gone; read where it got to from git, gh and the queue", .0.display()
    )]
    Stalled(Location),
    #[error(
        "the session ran past the cap of {} seconds it was spawned with and was stopped; read where it got to from git, gh and the queue", Seconds::from(*.0)
    )]
    Capped(Timeout),
    #[error("the session could not be started, or ended without finishing its turn")]
    Unspawned,
    #[error(transparent)]
    Unremembered(#[from] remember::Failure),
}
