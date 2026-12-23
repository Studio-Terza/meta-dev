#[derive(thiserror::Error, Debug)]
pub(crate) enum Ignored {
    #[error("a lead sentence that is not a valid body leaves a short owner reply quoted alone")]
    Unasked,
}
