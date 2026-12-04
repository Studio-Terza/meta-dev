use std::path::PathBuf;

pub struct Ledger;

pub struct Loader;

impl Loader {
    pub fn load(&self, at: &PathBuf) -> Ledger {
        Ledger
    }
}
