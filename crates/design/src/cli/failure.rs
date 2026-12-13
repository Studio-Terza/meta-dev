use std::io;

use design_ports::Unlisted;
use json_ports::JsonFailure;
use machine::Refusal;
use toml_ports::TomlFailure;
use transcript_ports::ReadFailure;

use design_messages::PullId;
use file_ports::Location;
use newtype::Wrapping;

use super::count::{Axis, Count, Counting, Permille, Sought};

#[derive(Debug, thiserror::Error)]
pub enum Failure {
    #[error(
        "usage: design [--workspace <dir>] [--harness <dir>] (ingest [--dry-run] | ledger [--day <YYYY-MM-DD>] | recall [--check] | tree [--measured] | memory | hook (stop | pre-tool-use | post-tool-use | --install) | findings <file> | wait (--until <RFC 3339 time> | --for <span such as 1h30m>) | reconcile [--dry-run] | version) | design lint [--timings] [<root>...]"
    )]
    Usage,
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
    #[error("no answer is recorded for the call it made next")]
    Unanswered,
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
    Unread(Count),
    #[error(
        "the spec file {spec} cannot be read as the typed spec model, so the ledger reports no totals for the \
         details it holds",
        spec = spec.display()
    )]
    Unbarred { spec: Location },
    #[error(
        "the store cites a detail of pull request {pull} that does not read as a project and a number, so the \
         ledger reports no totals",
        pull = pull.inner()
    )]
    Uncited { pull: PullId },
    #[error("a count of {what} is past what this machine holds, so the ledger reports no totals")]
    Unsized { what: Counting },
    #[error("the workspace local.toml does not read as its typed TOML, so this step names nothing: {0}")]
    Unconfigured(#[source] TomlFailure),
    #[error("the workspace local.toml cannot be read, so this step names nothing: {0}")]
    Unlocated(#[source] Refusal),
    #[error("this hook's record cannot be written, so nothing reads what it did: {0}")]
    Unremembered(#[source] Refusal),
}
