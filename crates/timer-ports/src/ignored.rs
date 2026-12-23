#[derive(thiserror::Error, Debug)]
pub(crate) enum Ignored {
    #[error("a later wall measured from an earlier one spans nothing")]
    Reversed,
    #[error("a span past chrono's range lands at the end of time")]
    Unbounded,
}
