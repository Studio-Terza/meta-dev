invariants::ignored! {
    pub(crate) enum Unlexed {
        NotThisGrammar => "text that does not lex or parse as this grammar is not this grammar; the caller reads it as absent or unspelled",
        OtherShape => "a lexing of another length or shape is not this form",
        Refused => "a slice the type it spells refuses, such as digits past an integer's range, does not read as that type",
    }
}
