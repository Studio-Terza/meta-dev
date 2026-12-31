use std::str::FromStr;

use json_derive::Foreign;
use json_ports::Format;
use toml_ports::{Toml, TomlFailure};

use super::ledger::{Budget, Ledger, Spent};
use crate::cli::request::Spec;

#[derive(Foreign, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    ledger: Budget,
}

impl FromStr for Config {
    type Err = TomlFailure;

    fn from_str(text: &str) -> Result<Config, TomlFailure> {
        Toml::read(text)
    }
}

impl Config {
    pub const WRITTEN: &'static str = include_str!("../../../../config.toml");

    pub fn ledger(&self, spent: &Spent, specs: &[Spec]) -> Ledger {
        spent.billed(self.ledger, specs)
    }
}
