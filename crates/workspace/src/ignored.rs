invariants::ignored! {
    pub(crate) enum Ignored {
        Unparsed => "a manifest above the root that does not parse lists no member of it",
        Outside => "a path outside the tree is shown as it is",
        Unread => "a manifest above the root, a smells file or a cached query that cannot be read counts as absent; an unreadable source still fails the lint",
        Unfiled => "a path whose first part names no target folder is not in a tests, examples or benches target",
    }
}
