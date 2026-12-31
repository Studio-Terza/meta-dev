use invariants::Ignore;

#[derive(strum::Display, Clone, Copy, Debug)]
pub(crate) enum Unlexed {
    #[strum(
        serialize = "text that does not lex or parse as this grammar is not this grammar; the caller reads it as absent or unspelled"
    )]
    NotThisGrammar,
    #[strum(serialize = "a lexing of another length or shape is not this form")]
    OtherShape,
    #[strum(
        serialize = "a slice the type it spells refuses, such as digits past an integer's range, does not read as that type"
    )]
    Refused,
}

impl Ignore for Unlexed {}
