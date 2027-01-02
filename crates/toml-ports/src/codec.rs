use file_ports::Text;
use json_ports::{Decode, Encode, Format};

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
    #[must_use]
    pub fn misread<Read: Decode>(text: &Text) -> Option<Text> {
        match text.decoded::<Toml, Read>() {
            Ok(_) => None,
            Err(unread) => Some(Text::new(unread.to_string())),
        }
    }

    pub fn written<Written: Encode + ?Sized>(value: &Written) -> Result<Text, TomlFailure> {
        Ok(Text::new(toml::to_string(value)?))
    }
}
