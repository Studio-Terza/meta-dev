invariants::ignored! {
    pub(crate) enum Ignored {
        Outside => "a path outside a root has no form relative to it, so it is given as it is",
        Unformattable => "a Display that fails to write yields empty bytes",
        Uncountable => "more bytes than a size can count are the most it can count",
        Unnamed => "a file whose name does not read as what was asked for is not one of those",
        Unreadable => "metadata that cannot be read reads as a missing path",
    }
}
