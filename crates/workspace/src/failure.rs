use file_ports::{FileFailure, Location};
use toml_ports::Unread;

#[derive(Debug, thiserror::Error)]
pub enum Unfound {
    #[error("cannot read {path}: {source}")]
    Read { path: Location, source: FileFailure },
    #[error("cannot parse {path}: {source}")]
    Manifest { path: Location, source: Unread },
    #[error("no Rust sources found under {path}")]
    NoSources { path: Location },
}
