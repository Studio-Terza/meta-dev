use file_ports::Line;
use json_ports::{Decode, Encode, Format};
use toml::Spanned;

#[derive(Debug)]
pub struct Toml;

#[derive(Debug, thiserror::Error)]
pub enum TomlFailure {
    #[error(transparent)]
    Read(#[from] toml::de::Error),
    #[error(transparent)]
    Write(#[from] toml::ser::Error),
}

impl Format for Toml {
    type Failure = TomlFailure;

    fn decoded<Read: Decode>(text: &str) -> Result<Read, TomlFailure> {
        Toml::read(text)
    }
}

impl Toml {
    pub fn read<Read: Decode>(text: &str) -> Result<Read, TomlFailure> {
        Ok(toml::from_str(text)?)
    }

    pub fn written<Written: Encode + ?Sized>(value: &Written) -> Result<String, TomlFailure> {
        Ok(toml::to_string(value)?)
    }

    #[must_use]
    pub fn line<Read>(placed: &Spanned<Read>, text: &str) -> Line {
        text.get(..placed.span().start).map_or(Line::FIRST, Line::after)
    }
}
