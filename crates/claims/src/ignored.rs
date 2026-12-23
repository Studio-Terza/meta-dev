#[derive(thiserror::Error, Debug)]
pub(crate) enum Ignored {
    #[error("a word neither the language nor a derive of ours gives a meaning is only a name")]
    Unknown,
}
