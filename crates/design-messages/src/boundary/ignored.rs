invariants::ignored! {
    pub(crate) enum Ignored {
        Unasked => "a lead sentence that is not a valid body leaves a short owner reply quoted alone",
        Unlined => "picked lines that are all blank or absent leave the message unquoted",
    }
}
