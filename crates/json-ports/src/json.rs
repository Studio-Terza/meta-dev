use crate::{Decode, Encode, Format};

#[derive(Clone, Copy, Debug)]
pub enum Json {
    Compact,
    Pretty,
}

#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct JsonFailure(#[from] serde_json::Error);

impl JsonFailure {
    #[must_use]
    pub fn unread(said: &'static str) -> JsonFailure {
        JsonFailure(<serde_json::Error as serde::de::Error>::custom(said))
    }
}

impl Format for Json {
    type Failure = JsonFailure;

    fn decoded<Read: Decode>(text: &str) -> Result<Read, JsonFailure> {
        Json::read(text)
    }
}

impl Json {
    pub fn read<Read: Decode>(text: &str) -> Result<Read, JsonFailure> {
        Ok(serde_json::from_str(text)?)
    }

    #[must_use]
    pub fn first<Read: Decode>(text: &str) -> Option<Result<Read, JsonFailure>> {
        Json::every(text).next()
    }

    pub fn every<Read: Decode>(text: &str) -> impl Iterator<Item = Result<Read, JsonFailure>> {
        serde_json::Deserializer::from_str(text).into_iter().map(|read| read.map_err(JsonFailure::from))
    }

    pub fn written<Written: Encode + ?Sized>(self, value: &Written) -> Result<String, JsonFailure> {
        Ok(match self {
            Json::Compact => serde_json::to_string(value)?,
            Json::Pretty => serde_json::to_string_pretty(value)?,
        })
    }
}
