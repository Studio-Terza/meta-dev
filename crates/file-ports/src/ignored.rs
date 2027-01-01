use invariants::Ignore;

#[derive(strum::Display, Clone, Copy, Debug)]
pub(crate) enum Ignored {
    #[strum(serialize = "a path outside a folder has no form relative to it, so it is given as it is")]
    Outside,
    #[strum(serialize = "a Display that fails to write yields empty bytes")]
    Unformattable,
    #[strum(serialize = "more bytes than a size can count are the most it can count")]
    Uncountable,
    #[strum(serialize = "a file whose name does not read as what was asked for is not one of those")]
    Unnamed,
    #[strum(serialize = "metadata that cannot be read reads as a missing path")]
    Unreadable,
}

impl Ignore for Ignored {}
