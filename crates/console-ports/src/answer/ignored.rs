use invariants::Ignore;

#[derive(strum::Display, Clone, Copy, Debug)]
pub(crate) enum Ignored {
    #[strum(serialize = "an answer that cannot be written to standard output or error exits with failure")]
    Unwritable,
}

impl Ignore for Ignored {}
