#![deny(clippy::wildcard_enum_match_arm)]

use std::num::ParseIntError;

use derive::Foreign;
use file_ports::Location;
use grammar::Grammar;
use grammar::lines::Lines;
use machine::Request;
use newtype::{Display, Newtype};

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "id", words("-u"), timeout = 60, answer = heard(Uid))]
pub struct UserId {
    pub directory: Location,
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

impl Grammar<'_> for Uid {
    type Unread = Unidentified;

    fn parsed(printed: &str) -> Result<Uid, Unidentified> {
        let first = Lines::from(printed).into_iter().next().ok_or(Unidentified::Empty)?;
        Ok(Uid::new(first.parse()?))
    }
}
