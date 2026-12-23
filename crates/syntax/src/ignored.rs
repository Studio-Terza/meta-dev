invariants::ignored! {
    pub(crate) enum Ignored {
        Unparsed => "tokens that do not parse as the syntax asked for are not that syntax, so they name nothing here",
        BeyondRange => "a token longer than usize ends the scan of comment lines",
    }
}
