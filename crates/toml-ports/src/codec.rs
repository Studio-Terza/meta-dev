use file_ports::Text;
use json_ports::{Decode, Encode};
use toml::{de, from_str, ser, to_string};

#[derive(Debug)]
pub struct Toml;

pub trait Configured: Decode {
    fn configured() -> Result<Self, Unread>;
}

#[derive(Clone, Debug, thiserror::Error)]
#[error(transparent)]
pub struct Unread(#[from] de::Error);

#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct Unwritten(#[from] ser::Error);

impl Toml {
    pub fn read<Read: Decode>(text: &Text) -> Result<Read, Unread> {
        Ok(from_str(text.as_ref())?)
    }

    pub fn written<Written: Encode + ?Sized>(value: &Written) -> Result<Text, Unwritten> {
        Ok(Text::new(to_string(value)?))
    }
}
