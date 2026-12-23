#[derive(thiserror::Error, Debug)]
pub(super) enum Ignored {
    #[error("a file without a transcript extension and a session id stem is not a session")]
    NotATranscript,
}
