use file_ports::{Line, Text};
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

    fn read<Read: Decode>(text: &str) -> Result<Read, TomlFailure> {
        Ok(toml::from_str(text)?)
    }
}

impl Toml {
    pub fn written<Written: Encode + ?Sized>(value: &Written) -> Result<Text, TomlFailure> {
        Ok(Text::new(toml::to_string(value)?))
    }

    #[must_use]
    pub fn line<Read>(placed: &Spanned<Read>, text: &str) -> Line {
        text.get(..placed.span().start).map_or(Line::FIRST, Line::after)
    }
}
