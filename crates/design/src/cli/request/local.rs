use file_ports::Text;
use invariants::Ignoring;
use toml_ports::{Toml, TomlFailure};

use super::ignored::Ignored;
use super::place::Given;

#[derive(Debug, Default, serde::Deserialize)]
pub struct Local {
    pub checkout: Option<Given>,
    pub queue: Option<Given>,
    pub specs: Option<Given>,
}

impl Local {
    pub fn written(text: &Text) -> Local {
        Local::read(text).ignoring(Ignored::Unconfigured).unwrap_or_default()
    }

    pub fn read(text: &Text) -> Result<Local, TomlFailure> {
        Toml::read(text.read())
    }
}
