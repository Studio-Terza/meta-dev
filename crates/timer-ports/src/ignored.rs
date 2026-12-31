use invariants::Ignore;

#[derive(strum::Display, Clone, Copy, Debug)]
pub(crate) enum Ignored {
    #[strum(serialize = "a later wall measured from an earlier one spans nothing")]
    Reversed,
    #[strum(serialize = "a span past chrono's range lands at the end of time")]
    Unbounded,
    #[strum(serialize = "text that is not an RFC 3339 time names no wall")]
    Unstamped,
}

impl Ignore for Ignored {}
