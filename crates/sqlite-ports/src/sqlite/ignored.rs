#[derive(thiserror::Error, Debug)]
pub(super) enum Ignored {
    #[error("a store folder or file that cannot be listed or dated counts as in use, so it is kept")]
    Unshelved,
    #[error("an age that does not read calls no store abandoned, so every store is kept")]
    Unlimited,
    #[error("a stale store that cannot be deleted stays as it is, and the next open tries again")]
    Unpruned,
}
