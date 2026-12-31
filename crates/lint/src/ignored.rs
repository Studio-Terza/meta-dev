use invariants::Ignore;

#[derive(strum::Display, Clone, Copy, Debug)]
pub(crate) enum Ignored {
    #[strum(serialize = "output that cannot be written has nowhere left to go; the verdict says Refused")]
    Unwritable,
    #[strum(
        serialize = "a workspace with no query cache directory holds no cached queries, so every asked query is stale"
    )]
    Uncached,
}

impl Ignore for Ignored {}
