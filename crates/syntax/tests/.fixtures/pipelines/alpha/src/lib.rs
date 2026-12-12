use std::fs;
use std::path::PathBuf;

use beta::{Ledger, Ledgered};

mod nested;

pub struct Reader;

pub struct Writer;

pub struct Amount(u32);

impl Reader {
    pub fn load(&self, path: &PathBuf) -> Result<Ledger, String> {
        fs::read_to_string(path).map(Ledger::from).map_err(|error| error.to_string())
    }

    pub fn wrap<T>(&self, item: T) -> Option<T> {
        Some(item)
    }

    pub fn count(&self, many: u32) -> Reader {
        Reader
    }

    pub fn fresh() -> Reader {
        Reader
    }

    pub fn merged(&self, other: &Reader, at: &PathBuf) -> Reader {
        Reader
    }

    pub fn seek(&self, at: &PathBuf, offset: u32) -> Ledger {
        Ledger::from(String::new())
    }

    pub fn cursor<'a>(&self, at: &Cursor<'a>, bytes: Vec<[u8; 4]>) -> Ledger {
        Ledger::from(String::new())
    }

    pub fn push<Item>(&self, item: Item, at: &PathBuf) -> Ledger {
        Ledger::from(String::new())
    }
}

fn opened(at: &PathBuf, many: Amount) -> Ledger {
    Ledger::from(String::new())
}

impl Writer {
    pub fn load(&self, path: &PathBuf) -> Result<Ledger, String> {
        std::fs::read_to_string(path).map(Ledger::from).map_err(|error| error.to_string())
    }

    pub fn wrap<U>(&self, item: U) -> Option<U> {
        Some(item)
    }

    pub fn count(&self, many: u64) -> Writer {
        Writer
    }

    pub fn merged(&self, other: &Writer, at: &PathBuf) -> Writer {
        Writer
    }

    pub fn seek(&self, at: &PathBuf, offset: u64) -> Ledger {
        Ledger::from(String::new())
    }

    pub fn cursor<'b>(&self, at: &Cursor<'b>, bytes: Vec<[u8; 8]>) -> Ledger {
        Ledger::from(String::new())
    }

    pub fn push<Item>(&self, item: Item, at: &PathBuf) -> Ledger {
        Ledger::from(String::new())
    }

    fn sweep(&self, at: &str) -> String {
        let read = std::fs::read_to_string(at).unwrap_or_default();
        let home = std::env::var("HOME").unwrap_or_default();
        self.save(&home);
        read
    }

    fn save(&self, at: &str) {
        std::fs::write(at, "").ok();
    }
}

fn closed(at: &PathBuf, many: Amount) -> Ledger {
    Ledger::from(String::new())
}

impl Sub for Amount {
    type Output = Amount;

    fn sub(self, other: Amount) -> Amount {
        Amount(self.0 - other.0)
    }
}

impl std::ops::Add for Amount {
    type Output = Amount;

    fn add(self, other: Amount) -> Amount {
        Amount(self.0 + other.0)
    }
}

impl Clone for Amount {
    fn clone(&self) -> Amount {
        Amount(self.0)
    }
}

impl beta::Ledgered for Amount {
    fn ledger(&self) -> Ledger {
        Ledger::from(String::new())
    }
}

impl serde::Serialize for Amount {
    fn serialize(&self, at: &str) -> String {
        serde_json::to_string(at).unwrap_or_default()
    }
}

pub trait Source {
    fn read(&self, at: &str) -> String;
}

pub trait Marker {}

pub trait Hold<V> {
    fn hold(&self, value: V) -> V;
}

fn main() {
    let home = std::env::var("HOME").unwrap_or_default();
    std::fs::write(&home, "").ok();
    std::mem::drop(home);
}

#[test]
fn reads(at: &str) -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    std::fs::read_to_string(home).unwrap_or_default()
}

fn tidy(at: &str) -> String {
    crate::helper(at);
    Vec::new();
    str::from_utf8(at);
    u32::from(at);
    std::io::stdin();
    std::fs::write(at, "").ok();
    at.to_owned()
}

pub struct Entry;

pub struct Record;

pub struct Opened;

pub struct Kept;

impl Entry {
    pub fn open(&self, at: &PathBuf) -> Opened {
        Opened
    }
}

impl Opened {
    pub fn read(&self) -> Ledger {
        Ledger::from(String::new())
    }
}

impl Record {
    pub fn open(&self, at: &PathBuf) -> Kept {
        Kept
    }
}

impl Kept {
    pub fn read(&self) -> Ledger {
        Ledger::from(String::new())
    }
}

pub struct Loader<Format>(Format);

pub struct Lines;

pub struct Words;

impl Loader<Lines> {
    pub fn seal(&self, at: &PathBuf) -> Ledger {
        Ledger::from(String::new())
    }
}

impl Loader<Words> {
    pub fn seal(&self, at: &PathBuf) -> Ledger {
        Ledger::from(String::new())
    }
}

impl<Format> Loader<Format> {
    pub fn sealed(&self, many: &Amount) -> Kept {
        Kept
    }
}

impl Reader {
    pub fn gathered(&self, from: &nested::Gatherer) -> Amount {
        Amount(0)
    }
}

impl Writer {
    pub fn gathered(&self, from: &nested::Gatherer) -> Amount {
        Amount(1)
    }
}
