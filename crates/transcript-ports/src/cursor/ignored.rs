invariants::ignored! {
    pub(super) enum Ignored {
        BeyondRange => "an offset advanced past i64::MAX advances nothing",
    }
}
