invariants::ignored! {
    pub(super) enum Ignored {
        BeyondRange => "an offset advanced past u32::MAX advances nothing",
    }
}
