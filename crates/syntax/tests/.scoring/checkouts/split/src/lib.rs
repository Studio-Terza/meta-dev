use std::path::PathBuf;

pub struct Ledger;

pub struct Alpha;

pub struct Beta;

impl Alpha {
    pub fn load(&self, at: &PathBuf) -> Ledger {
        Ledger
    }
}

impl Beta {
    pub fn load(&self, at: &PathBuf) -> Ledger {
        Ledger
    }
}
