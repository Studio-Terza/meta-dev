invariants::ignored! {
    pub(crate) enum Ignored {
        Unasked => "a lead sentence that is not a valid body leaves a short owner reply quoted alone",
        Uncut => "a span of a valid body that is not itself a valid body is not quoted",
    }
}
