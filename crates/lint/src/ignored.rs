#[derive(thiserror::Error, Debug)]
pub(crate) enum Ignored {
    #[error("a path outside the working directory is shown as it is")]
    Outside,
    #[error("a workspace with no query cache directory holds no cached queries, so every asked query is stale")]
    Uncached,
    #[error("a directory that cannot be listed holds no sources to read")]
    Unlisted,
}
