use std::io::{self};

use crate::Reader;

pub trait Store {
    fn read(&self, at: &str) -> String;
}

pub trait Keep<W> {
    fn keep(&self, value: W) -> W;
}

pub struct Gatherer;

impl Gatherer {
    pub fn load(&self, path: &std::path::PathBuf) -> Result<beta::Ledger, String> {
        Err(path.display().to_string())
    }

    pub fn reader(&self, from: &Reader) -> Reader {
        Reader::fresh()
    }

    fn gather(&self, at: &str) -> String {
        let read = std::fs::read_to_string(at).unwrap_or_default();
        let home = std::env::var("HOME").unwrap_or_default();
        self.save(&home);
        read
    }

    fn save(&self, at: &str) {
        super::Reader::fresh();
    }
}

fn main(at: &str) -> String {
    at.to_owned()
}

fn tidy(at: &str) -> String {
    crate::helper(at);
    Vec::new();
    str::from_utf8(at);
    u32::from(at);
    io::stdin();
    std::fs::write(at, "").ok();
    at.to_owned()
}
