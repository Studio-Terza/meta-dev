invariants::ignored! {
    pub(crate) enum Ignored {
        Unparsed => "tokens that do not parse as the syntax asked for are not that syntax, so they name nothing here",
        BeyondRange => "a token longer than usize ends the scan of comment lines",
        Unlisted => "a directory that cannot be listed holds no packages to read",
        Unresolved => "a root that does not resolve is walked by nothing; reading it later fails the lint with the reason",
        Outside => "a path outside the tree is shown as it is",
        Missing => "a candidate module file that cannot be resolved is not that module's file",
        Unhoused => "a file outside its package's directory resolves its attribute paths from the package root",
        Unread => "a manifest above the root, a smells file or a cached query that cannot be read counts as absent; an unreadable source still fails the lint",
        Unfiled =>"a path whose first part names no target folder is not in a tests, examples or benches target",
    }
}
