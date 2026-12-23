invariants::ignored! {
    pub(crate) enum Ignored {
        BeyondRange => "a length or position past the target integer's range saturates, or advances nothing",
        Unreadable => "metadata that cannot be read reads as a missing path",
    }
}
