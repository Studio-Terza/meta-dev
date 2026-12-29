invariants::ignored! {
    pub(crate) enum Ignored {
        Outside => "a path outside a root has no form relative to it, so it is given as it is",
        Unformattable => "a Display that fails to write yields empty bytes",
        Unreadable => "metadata that cannot be read reads as a missing path",
    }
}
