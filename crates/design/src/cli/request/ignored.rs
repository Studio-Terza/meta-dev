#[derive(thiserror::Error, Debug)]
pub(crate) enum Ignored {
    #[error("a task folder, task file or task time that cannot be read holds no running task")]
    Untasked,
    #[error(
        "a selection reply that does not parse as the asked JSON is counted unread, and the stop blocks naming the count"
    )]
    Unpicked,
    #[error("a prompt limit that does not read leaves the selection to one call, whose failure is counted unread")]
    Unlimited,
    #[error(
        "a model call that ran past its deadline, printed no JSON result or returned an error is counted unread by its cause, and recall --check fails while any is"
    )]
    Unreplied,
    #[error("a missing or unreadable queue file is an empty queue")]
    Unqueued,
    #[error("pull requests that cannot be listed close no queue item, so every item stays")]
    Undrained,
    #[error("a drained queue that cannot be written back stays as it was, and the next stop drains it again")]
    Unrewritten,
    #[error("a worktree head that does not read as a full commit sha counts as unpushed, so the worktree is kept")]
    Unheaded,
    #[error("a missing or unreadable workspace local.toml key names nothing, so a step that needs it is escalated")]
    Unconfigured,
    #[error(
        "a spec file that cannot be read gives no detail heading, so the pull request is unopened and that is escalated"
    )]
    Untitled,
    #[error("a record that cannot be written to the store is lost; the hook's reply stands")]
    Unremembered,
    #[error("a failed transcript lookup never blocks a stop; the stop proceeds as before")]
    Unanswered,
    #[error("a missing or unreadable ruling tree leaves the search to the single call over every owner message")]
    Unplanted,
    #[error(
        "a grown ruling tree that cannot be written keeps the tree as it was, and the next stop files the same messages again"
    )]
    Ungrafted,
    #[error("an id -u line that does not read as a number names no harness folder, so the hooks are not installed")]
    Unidentified,
    #[error("a path outside home has no home-relative form, so it is shown as given")]
    Outside,
    #[error("a file whose extension names no format design reads is no spec, memory or task file")]
    Unformatted,
    #[error("a command that is not plain shell was refused before it ran, so it merged or pushed nothing to follow")]
    Unplain,
    #[error("a gh pr merge whose pull request is not a number names no pull request, so its release is skipped")]
    Unnumbered,
    #[error("a gh pr merge whose -R is not owner/name names no repository, so the merge gate refuses it")]
    Unowned,
    #[error(
        "an open pull request whose comparison with main cannot be read is left as it is; the next reconcile compares it again"
    )]
    Uncompared,
    #[error("a command that is not plain shell places no write to probe; it is refused as unreadable")]
    Unprobed,
    #[error("a value that cannot be encoded as JSON is left out of the output it would have been a line of")]
    Unencoded,
    #[error(
        "a push whose branch, GitHub origin, pull request or commits cannot be read leaves the body's spec line as it was; the next push respells it"
    )]
    Unrespelled,
    #[error(
        "a reconcile lock that cannot be released is dropped when its process ends; until then each later pass in that process finds it taken and acts on nothing"
    )]
    Unreleased,
    #[error(
        "a build head that is not a full commit sha names no head, so the build reads as unversioned and the next reconcile installs main"
    )]
    Unversioned,
    #[error(
        "closed pull requests or worktrees that cannot be listed remove no worktree; the next reconcile lists them again"
    )]
    Unremoved,
    #[error("a run on a ref that is not an area/topic branch belongs to no pull request, so reconcile leaves it out")]
    Unbranched,
    #[error(
        "a cited spec file that cannot be read as the typed model holds no bars, so its details judge nothing at merge"
    )]
    Unbarred,
    #[error(
        "a merging pull's diff, a blame of one of its hunks or a blamed commit's message that cannot be read measures those lines as no churn; churn blocks nothing, so the merge goes on"
    )]
    Unblamed,
    #[error("a --day that is not YYYY-MM-DD is a usage failure, so the ledger prints nothing")]
    Undated,
    #[error(
        "a tool, program or verb the ledger does not name falls to its default activity: an unnamed tool coordinates, an unnamed program reads"
    )]
    Unclassed,
    #[error("a session the lead spawned no agent in has no subagents folder, so the ledger reads none for it")]
    Unnested,
    #[error("a session spawn whose brief does not read as message text is a usage failure, so no session is spawned")]
    Unspoken,
}
