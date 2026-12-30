#![deny(clippy::wildcard_enum_match_arm)]

use std::num::ParseIntError;
use std::str::FromStr;

use file_ports::Location;
use grammar::lines::Lines;
use json_derive::Foreign;
use machine_derive::Request;
use newtype::Newtype;
use newtype_derive::{Display, Newtype};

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

#[derive(Newtype, Display, Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Uid(u32);

#[derive(Debug, thiserror::Error)]
pub enum Unidentified {
    #[error("id -u printed nothing")]
    Empty,
    #[error("id -u printed no number")]
    Unnumbered(#[from] ParseIntError),
}

impl FromStr for Uid {
    type Err = Unidentified;

    fn from_str(printed: &str) -> Result<Uid, Unidentified> {
        let Ok(lines) = printed.parse::<Lines<String>>();
        let first = lines.into_iter().next().ok_or(Unidentified::Empty)?;
        Ok(Uid::new(first.parse()?))
    }
}
