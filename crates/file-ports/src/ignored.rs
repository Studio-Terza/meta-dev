#[derive(thiserror::Error, Debug)]
pub(crate) enum Ignored {
    #[error("a held file outside the directory asked for is not one of its entries")]
    Apart,
    #[error("a length or position past the target integer's range saturates, or advances nothing")]
    BeyondRange,
    #[error("metadata that cannot be read reads as a missing path")]
    Unreadable,
}
