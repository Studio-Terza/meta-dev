use invariants::Ignore;

#[derive(strum::Display, Clone, Copy, Debug)]
pub(crate) enum Ignored {
    #[strum(
        serialize = "braces that hold no statements and no list hold no code of ours to judge; the compiler reads derives"
    )]
    Unparsed,
    #[strum(serialize = "a token longer than usize ends the scan of comments")]
    BeyondRange,
    #[strum(serialize = "a document outside the workspace holds no item and no use of ours")]
    Beyond,
    #[strum(serialize = "a directory that cannot be listed holds no sources to read")]
    Unlisted,
}

impl Ignore for Ignored {}
