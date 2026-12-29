use grammar::Grammar;
use json_derive::Foreign;
use toml_ports::{Toml, TomlFailure};

use super::harness::Aging;
use super::ledger::Budget;
use super::wait::Watching;

#[derive(Foreign, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    watch: Watching,
    tasks: Aging,
    ledger: Budget,
}

impl Grammar for Config {
    type Unread = TomlFailure;

    fn parsed(text: &str) -> Result<Config, TomlFailure> {
        Toml::read(text)
    }
}

impl Config {
    pub const WRITTEN: &'static str = include_str!("../../../../config.toml");

    pub fn watch(&self) -> Watching {
        self.watch
    }

    pub fn tasks(&self) -> Aging {
        self.tasks
    }

    pub fn ledger(&self) -> Budget {
        self.ledger
    }
}
