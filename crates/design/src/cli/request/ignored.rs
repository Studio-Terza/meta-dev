use invariants::Ignore;

#[derive(strum::Display, Clone, Copy, Debug)]
pub(crate) enum Ignored {
    #[strum(serialize = "a missing or unreadable workspace local.toml key names nothing, so what needs it is left out")]
    Unconfigured,
    #[strum(
        serialize = "an id -u line that does not read as a number names no harness folder, so the hooks are not installed"
    )]
    Unidentified,
    #[strum(
        serialize = "a value that cannot be encoded as JSON is left out of the output it would have been a line of"
    )]
    Unencoded,
}

impl Ignore for Ignored {}
