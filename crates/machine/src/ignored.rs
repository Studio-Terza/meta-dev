#[derive(thiserror::Error, Debug)]
pub(crate) enum Ignored {
    #[error("a progress line that cannot be written is lost, and the machine goes on to its next step")]
    Unsaid,
}
