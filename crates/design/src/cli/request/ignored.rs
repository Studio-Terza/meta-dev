invariants::ignored! {
    pub(crate) enum Ignored {
        Unconfigured => "a missing or unreadable workspace local.toml key names nothing, so what needs it is left out",
        Unidentified => "an id -u line that does not read as a number names no harness folder, so the hooks are not installed",
        Unencoded => "a value that cannot be encoded as JSON is left out of the output it would have been a line of",
    }
}
