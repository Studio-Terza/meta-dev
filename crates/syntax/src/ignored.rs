invariants::ignored! {
    pub(crate) enum Ignored {
        Unparsed => "tokens that do not parse as the syntax asked for are not that syntax, so they name nothing here",
        BeyondRange => "a token longer than usize ends the scan of comment lines",
        Unlisted => "a directory that cannot be listed holds no packages to read",
        Outside => "a path outside the tree is shown as it is",
        Missing => "a candidate module file that cannot be resolved is not that module's file",
        Unhoused => "a file outside its package's directory resolves its attribute paths from the package root",
        Unsmelled => "a workspace with no smells file lists no places the owner called smelly",
        Unfiled =>"a path whose first part names no target folder is not in a tests, examples or benches target",
    }
}
