invariants::ignored! {
    pub(crate) enum Ignored {
        Reversed => "a later wall measured from an earlier one spans nothing",
        Unbounded => "a span past chrono's range lands at the end of time",
        Unstamped => "text that is not an RFC 3339 time names no wall",
    }
}
