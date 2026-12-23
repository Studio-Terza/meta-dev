#[derive(thiserror::Error, Debug)]
pub enum Ignored {
    #[error("a generated value the check refuses is filtered out of the strategy")]
    Refused,
}
