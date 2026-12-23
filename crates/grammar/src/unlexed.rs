#[derive(thiserror::Error, Debug)]
pub(crate) enum Unlexed {
    #[error(
        "text that does not lex or parse as this grammar is not this grammar; the caller reads it as absent or unspelled"
    )]
    NotThisGrammar,
    #[error("digits past the target integer's range do not read as this number")]
    OutOfRange,
}
