mod codec;
mod document;

pub use codec::{Toml, TomlFailure};
pub use document::{Document, Key, Switch, Table, Value};
