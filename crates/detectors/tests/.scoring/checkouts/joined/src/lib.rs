use std::path::PathBuf;

pub struct Ledger;

pub struct Loader;

impl Loader {
    pub fn load(&self, at: &PathBuf) -> Ledger {
        Ledger
    }
}

pub struct Tally;

pub struct First;

pub struct Second;

impl First {
    pub fn counted(&self, said: &std::ffi::OsString) -> Tally {
        Tally
    }
}

impl Second {
    pub fn counted(&self, said: &std::ffi::OsString) -> Tally {
        Tally
    }
}
