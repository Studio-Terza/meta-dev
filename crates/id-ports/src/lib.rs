#![deny(clippy::wildcard_enum_match_arm)]

use std::str::FromStr;

use file_ports::Location;
use json_derive::Foreign;
use json_ports::{Json, JsonFailure};
use machine_derive::Request;
use newtype_derive::{Deserialize, Display, Newtype};

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "id", words("-u"), timeout = 60, answer = heard(Uid))]
pub struct UserId {
    directory: Location,
}

impl UserId {
    #[must_use]
    pub fn new(directory: Location) -> UserId {
        UserId { directory }
    }
}

#[derive(Newtype, Deserialize, Display, Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Uid(u32);

#[derive(Debug, thiserror::Error)]
pub enum Unidentified {
    #[error("id -u printed nothing")]
    Empty,
    #[error("id -u printed no number")]
    Unnumbered(#[from] JsonFailure),
}

impl FromStr for Uid {
    type Err = Unidentified;

    fn from_str(printed: &str) -> Result<Uid, Unidentified> {
        Ok(Json::first(printed).ok_or(Unidentified::Empty)??)
    }
}
