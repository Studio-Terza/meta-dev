invariants::ignored! {
    pub(crate) enum Ignored {
        BeyondRange => "a length or position past the target integer's range saturates, or advances nothing",
        Unformattable => "a Display that fails to write yields empty bytes",
        Outside => "a path that is not inside a base names no part below it",
        Unreadable => "metadata that cannot be read reads as a missing path",
    }
}
