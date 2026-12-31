use invariants::Ignore;

#[derive(strum::Display, Clone, Copy, Debug)]
pub enum Ignored {
    #[strum(
        serialize = "a missing or unreadable workspace local.toml names no specs, so an edit is typed only when it is of local.toml itself"
    )]
    Unconfigured,
}

impl Ignore for Ignored {}
