#![deny(clippy::wildcard_enum_match_arm)]

use std::num::ParseIntError;
use std::str::FromStr;

use file_ports::Location;
use grammar::{Listing, Spelt};
use json_derive::Foreign;
use machine_derive::Request;
use newtype_derive::{Display, Newtype};

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "id", words("-u"), timeout = 60, answer = listed(Uid))]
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

impl FromStr for Uid {
    type Err = ParseIntError;

    fn from_str(text: &str) -> Result<Uid, ParseIntError> {
        text.parse().map(Uid)
    }
}

impl Listing for Uid {
    type Item = Uid;
    type Unread = ParseIntError;

    fn listed(printed: &str) -> Result<Vec<Uid>, ParseIntError> {
        Uid::lined(printed)
    }
}
