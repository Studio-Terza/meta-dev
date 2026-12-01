use file_ports::FileFailure;
use grammar::detail::Unheaded;
use toml_ports::TomlFailure;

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
    Unreadable(#[source] FileFailure),
    #[error(transparent)]
    Toml(TomlFailure),
    #[error(transparent)]
    Spec(Unheaded),
}
