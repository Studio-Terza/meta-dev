use file_ports::Text;
use machine::Refusal;
use toml_ports::{Toml, TomlFailure};

use super::local::Local;
use super::queue::Queue;
use super::spec::Spec;

#[derive(strum::Display, json_derive::Ours, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Typed {
    #[strum(serialize = "the workspace local.toml")]
    Local,
    #[strum(serialize = "the queue")]
    Queue,
    #[strum(serialize = "the spec")]
    Spec,
}

#[derive(Debug, thiserror::Error)]
pub enum Unread {
    #[error("it cannot be read back: {0}")]
    Unreadable(#[source] Refusal),
    #[error(transparent)]
    Toml(TomlFailure),
}

impl Typed {
    pub fn reread(self, read: Result<Text, Refusal>) -> Result<Text, Unread> {
        let text = read.map_err(Unread::Unreadable)?;
        let parsed = match self {
            Typed::Local => Local::read(&text).map(|_local| text),
            Typed::Queue => Toml::read(text.read()).map(|_queue: Queue| text),
            Typed::Spec => Toml::read(text.read()).map(|_spec: Spec| text),
        };
        parsed.map_err(Unread::Toml)
    }
}
