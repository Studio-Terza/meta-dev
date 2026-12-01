invariants::ignored! {
    pub(super) enum Ignored {
        Unshelved => "a store folder or file that cannot be listed or dated counts as in use, so it is kept",
        Touched => "a store written within the last day is in use, so it is kept",
        Unpruned => "a stale store that cannot be deleted stays as it is, and the next open tries again",
    }
}
