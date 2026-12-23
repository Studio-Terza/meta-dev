use json_ports::{Decode, Encode};
use toml::{de, from_str, ser, to_string};

#[derive(Debug)]
pub struct Toml;

#[derive(Debug, thiserror::Error)]
pub enum TomlFailure {
    #[error(transparent)]
    Read(#[from] de::Error),
    #[error(transparent)]
    Write(#[from] ser::Error),
}

impl Toml {
    pub fn read<Read: Decode>(text: &str) -> Result<Read, TomlFailure> {
        Ok(from_str(text)?)
    }

    pub fn written<Written: Encode + ?Sized>(value: &Written) -> Result<String, TomlFailure> {
        Ok(to_string(value)?)
    }
}
