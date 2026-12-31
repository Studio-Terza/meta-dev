invariants::ignored! {
    pub(crate) enum Ignored {
        Untasked => "a task folder, task file or task time that cannot be read holds no running task",
        Unreplied => "a model call that ran past its deadline, printed no JSON result, returned an error or held no list in the asked schema is counted unread by its cause, and recall --check fails while any is",
        Unqueued => "a missing or unreadable queue file is an empty queue",
        Undrained => "pull requests that cannot be listed close no queue item, so every item stays",
        Unrewritten => "a drained queue that cannot be written back stays as it was, and the next stop drains it again",
        Unconfigured => "a missing or unreadable workspace local.toml key names nothing, so what needs it is left out",
        Untitled => "a spec file that cannot be read as the typed model gives no detail, so its details are listed without titles",
        Unremembered =>"a record that cannot be written to the store is lost; the hook's reply stands",
        Unanswered =>"a failed transcript lookup never blocks a stop; the stop proceeds as before",
        Unplanted => "a missing or unreadable ruling tree leaves the search to the single call over every owner message",
        Ungrafted => "a grown ruling tree that cannot be written keeps the tree as it was, and the next stop files the same messages again",
        Unidentified => "an id -u line that does not read as a number names no harness folder, so the hooks are not installed",
        Unencoded => "a value that cannot be encoded as JSON is left out of the output it would have been a line of",
        Unclassed => "a tool, program or verb the ledger does not name falls to its default activity: an unnamed tool coordinates, an unnamed program reads",
        Unnested => "a session the lead spawned no agent in has no subagents folder, so the ledger reads none for it",
        Unfronted => "a memory file whose front matter does not read is listed by its file name alone and cites no message",
    }
}
