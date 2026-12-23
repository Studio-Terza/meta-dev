use file_ports::{Joint, Text};
use serde_json::{Deserializer, Error, from_str, to_string, to_string_pretty};

use crate::{Decode, Encode};

#[derive(Clone, Copy, Debug)]
pub enum Json {
    Compact,
    Pretty,
}

#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct JsonFailure(#[from] Error);

impl Json {
    pub fn read<Read: Decode>(text: &Text) -> Result<Read, JsonFailure> {
        Ok(from_str(text.as_ref())?)
    }

    pub fn every<Read: Decode>(text: &Text) -> impl Iterator<Item = Result<Read, JsonFailure>> {
        Deserializer::from_str(text.as_ref()).into_iter().map(|read| read.map_err(JsonFailure::from))
    }

    pub fn written<Written: Encode + ?Sized>(self, value: &Written) -> Result<Text, JsonFailure> {
        Ok(match self {
            Json::Compact => Text::new(to_string(value)?),
            Json::Pretty => Joint::Lines.joining([to_string_pretty(value)?]),
        })
    }
}
