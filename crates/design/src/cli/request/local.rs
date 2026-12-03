use file_ports::Text;
use invariants::Ignoring;
use machine::Refusal;
use toml_ports::{Toml, TomlFailure};

use super::ignored::Ignored;
use super::place::Given;

#[derive(Debug, Default, serde::Deserialize)]
pub struct Local {
    pub checkout: Option<Given>,
    pub queue: Option<Given>,
    pub specs: Option<Given>,
    pub work: Option<Session>,
}

#[derive(Debug, serde::Deserialize)]
pub struct Session {
    pub transcript: Given,
    pub brief: Given,
}

impl Local {
    pub fn heard(read: Result<Text, Refusal>) -> Local {
        let text = read.ignoring(Ignored::Unconfigured);
        text.and_then(|written| Local::read(&written).ignoring(Ignored::Unconfigured)).unwrap_or_default()
    }

    pub fn read(text: &Text) -> Result<Local, TomlFailure> {
        Toml::read(text.read())
    }
}
