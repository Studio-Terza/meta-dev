use crate::Offset;

#[derive(Debug, thiserror::Error)]
pub enum ReadFailure {
    #[error("a transcript read past {0} runs beyond the largest offset a file has")]
    Uncounted(Offset),
}
