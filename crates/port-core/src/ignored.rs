invariants::ignored! {
    pub(crate) enum Ignored {
        Unreleased => "a release that fails as its hold drops leaves the resource in the state its next acquisition reads",
    }
}
