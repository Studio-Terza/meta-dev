invariants::ignored! {
    pub(super) enum Ignored {
        Unshelved => "a store folder or file that cannot be listed or dated counts as in use, so it is kept",
        Unlimited => "an age that does not read calls no store abandoned, so every store is kept",
        Unpruned => "a stale store that cannot be deleted stays as it is, and the next open tries again",
    }
}
