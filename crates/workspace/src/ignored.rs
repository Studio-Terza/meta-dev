#[derive(thiserror::Error, Debug)]
pub(crate) enum Ignored {
    #[error("a manifest above the root that does not parse lists no member of it")]
    Unparsed,
    #[error("a path outside the tree is shown as it is")]
    Outside,
    #[error(
        "a manifest above the root, a smells file or a cached query that cannot be read counts as absent; an unreadable source still fails the lint"
    )]
    Unread,
}
