invariants::ignored! {
    pub enum Ignored {
        Unconfigured => "a missing or unreadable workspace local.toml names no queue and no specs, so an edit is typed only when it is of local.toml itself",
        Untitled => "a spec file that cannot be read as the typed model gives no detail, so what it would have said of one is unknown",
    }
}
