#[derive(thiserror::Error, Debug)]
pub(crate) enum Ignored {
    #[error("tokens that do not parse as the syntax asked for are not that syntax, so they are read as the next one")]
    Unparsed,
    #[error("a token longer than usize ends the scan of comment lines")]
    BeyondRange,
}
