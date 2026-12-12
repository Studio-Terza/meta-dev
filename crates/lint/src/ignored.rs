invariants::ignored! {
    pub(crate) enum Ignored {
        Unwritable => "output that cannot be written has nowhere left to go; the verdict says Refused",
        Outside => "a path outside the working directory is shown as it is",
        Uncached => "a workspace with no query cache directory holds no cached queries, so every asked query is stale",
        Unlisted => "a directory that cannot be listed holds no sources to read",
    }
}
