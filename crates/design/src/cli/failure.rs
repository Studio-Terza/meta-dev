use std::io;

use design_ports::Unlisted;
use json_ports::JsonFailure;
use machine::{Exhausted, Refusal};
use timer_ports::{Elapsed, Timeout};
use toml_ports::TomlFailure;
use transcript_ports::ReadFailure;

use file_ports::Location;

use super::count::{Axis, Permille, Sought};
use super::request::Unread;

#[derive(Debug, thiserror::Error)]
pub enum Failure {
    #[error(
        "usage: design [--workspace <dir>] [--harness <dir>] (ingest [--dry-run] | ledger [--day <YYYY-MM-DD>] | recall [--check] | tree [--measured] | memory | hook (stop | pre-tool-use | post-tool-use | --install) | findings <file> | wait (--until <RFC 3339 time> | --for <span such as 1h30m> [--log <file the job writes>]) | session --for <span such as 1h30m> --brief <file appended to the system prompt> (--fresh | --resume) <session id> <what to do> | reconcile [--dry-run] | version) | design lint [--timings] [<root>...]"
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
    #[error("cannot read the transcripts: {0}")]
    Read(#[from] ReadFailure),
    #[error("cannot hear the hook input: {0}")]
    Deaf(#[source] io::Error),
    #[error("cannot read the hook input: {0}")]
    Unheard(#[source] JsonFailure),
    #[error("cannot write the queue: {0}")]
    Unqueued(#[source] Refusal),
    #[error("cannot write the queue: the workspace local.toml names no queue path")]
    Unplaced,
    #[error("the queue does not read as its typed TOML, so it is left as it is: {0}")]
    Unparsed(#[source] TomlFailure),
    #[error("cannot read the findings file: {0}")]
    Unfound(#[source] Refusal),
    #[error(
        "the findings file is refused: every field is typed, so a findings file reads as a verdict and findings, each \
         with a kind, the workspace paths and line ranges it is at, and at most a count, a commit, a message id and \
         a spec detail: {0}"
    )]
    Unfindable(#[source] TomlFailure),
    #[error("cannot render the queue as TOML: {0}")]
    Unwritten(#[source] TomlFailure),
    #[error("cannot read the user id that names the harness folder")]
    Unidentified,
    #[error("cannot render the hook settings: {0}")]
    Render(#[source] JsonFailure),
    #[error("cannot render the ruling tree: {0}")]
    Unplanted(#[source] JsonFailure),
    #[error("the ruling tree's build reply does not read as nodes, so nothing was planted; run it again")]
    Unbuilt,
    #[error("no ruling tree is planted in .meta/rulings.json, so memory has nothing to file into; run design tree")]
    Unrooted,
    #[error("the workspace settings do not read as JSON, so they are left as they are: {0}")]
    Unsettled(#[source] JsonFailure),
    #[error("cannot read or write the workspace settings: {0}")]
    Unsaved(#[source] Refusal),
    #[error("the environment does not name \"PATH\", so the launch agent could not find design")]
    Pathless,
    #[error("cannot render the launch agent: {0}")]
    Unlisted(#[source] Unlisted),
    #[error("launchctl did not load the launch agent")]
    Unlaunched,
    #[error(transparent)]
    Unanswered(#[from] Exhausted),
    #[error("cannot reconcile: the workspace local.toml names no checkout and the repository it pushes to")]
    Uncheckedout,
    #[error("cannot reconcile: the open pull requests or the recent runs cannot be read")]
    Unobserved,
    #[error("cannot reconcile: the reconcile lock cannot be taken: {0}")]
    Unlockable(#[source] Refusal),
    #[error("reconcile planned actions that it could not carry out")]
    Unemitted,
    #[error("this design was not built by an install, so it names no head")]
    Unversioned,
    #[error("unclassified by {axis}: {measured} per mille, over the budget of {at_most}")]
    Unclassified { axis: Axis, measured: Permille, at_most: Permille },
    #[error(
        "nothing has written {} for twenty minutes, so the job this wait watches is gone; read where it got to from git, gh and the queue", .0.display()
    )]
    Stalled(Location),
    #[error(
        "the session ran past the cap of {} seconds it was spawned with and was stopped; read where it got to from git, gh and the queue", Elapsed::from(*.0).seconds()
    )]
    Capped(Timeout),
    #[error("the session could not be started, or ended without finishing its turn")]
    Unspawned,
    #[error("cannot read the recall record crates/design/recall.toml: {0}")]
    Unfiled(#[source] Refusal),
    #[error("the recall record does not read as its typed TOML: {0}")]
    Unrecorded(#[source] TomlFailure),
    #[error(
        "the recall record measured search {recorded}, but the search now digests to {current}; run design recall on the held-out slice and commit its record"
    )]
    Stale { recorded: Sought, current: Sought },
    #[error(
        "the recall record could not read {0} of its model replies, so it measures nothing; run design recall again"
    )]
    Unread(Unread),
}
