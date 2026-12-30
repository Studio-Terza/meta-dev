use file_ports::Text;
use machine::Refusal;
use toml_ports::{Toml, TomlFailure};

use super::local::Configured;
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
    pub fn reread(self, read: Result<Text, Refusal>) -> Result<Typed, Unread> {
        let text = read.map_err(Unread::Unreadable)?;
        match self {
            Typed::Local => text.decoded::<Toml, Configured>().map(|_local| self).map_err(Unread::Toml),
            Typed::Queue => text.decoded::<Toml, Queue>().map(|_queue| self).map_err(Unread::Toml),
            Typed::Spec => text.decoded::<Toml, Spec>().map(|_spec| self).map_err(Unread::Toml),
        }
    }
}
