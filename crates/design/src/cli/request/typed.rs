use file_ports::Text;
use grammar::detail::{Spec, Unheaded};
use machine::Refusal;
use toml_ports::{Toml, TomlFailure};

use super::local::Local;
use super::queue::Queue;

#[derive(strum::Display, Clone, Copy, Debug, PartialEq, Eq)]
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
    #[error(transparent)]
    Spec(Unheaded),
}

impl Typed {
    pub fn reread(self, read: Result<Text, Refusal>) -> Result<Typed, Unread> {
        let text = read.map_err(Unread::Unreadable)?;
        match self {
            Typed::Local => Local::read(&text).map(|_local| self).map_err(Unread::Toml),
            Typed::Queue => Toml::read::<Queue>(text.read()).map(|_queue| self).map_err(Unread::Toml),
            Typed::Spec => Spec::read(text.read()).map(|_spec| self).map_err(Unread::Spec),
        }
    }
}
