use serde::de::Error as Custom;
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

impl JsonFailure {
    #[must_use]
    pub fn unread(said: &'static str) -> JsonFailure {
        JsonFailure(<Error as Custom>::custom(said))
    }
}

impl Json {
    pub fn read<Read: Decode>(text: &str) -> Result<Read, JsonFailure> {
        Ok(from_str(text)?)
    }

    #[must_use]
    pub fn first<Read: Decode>(text: &str) -> Option<Result<Read, JsonFailure>> {
        Json::every(text).next()
    }

    pub fn every<Read: Decode>(text: &str) -> impl Iterator<Item = Result<Read, JsonFailure>> {
        Deserializer::from_str(text).into_iter().map(|read| read.map_err(JsonFailure::from))
    }

    pub fn written<Written: Encode + ?Sized>(self, value: &Written) -> Result<String, JsonFailure> {
        Ok(match self {
            Json::Compact => to_string(value)?,
            Json::Pretty => to_string_pretty(value)?,
        })
    }
}
