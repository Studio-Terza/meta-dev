#[derive(thiserror::Error, Debug)]
pub(crate) enum Ignored {
    #[error("an answer that cannot be written to standard output or error exits with failure")]
    Unwritable,
}
