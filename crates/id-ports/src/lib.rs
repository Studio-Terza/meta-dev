#![deny(clippy::wildcard_enum_match_arm)]

use file_ports::{Location, Text};
use grammar::Grammar;
use grammar::lines::Lines;
use json_derive::Foreign;
use machine_derive::Request;
use newtype_derive::{Display, Newtype};
use number_ports::{Count, Unnumbered};

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "id", words("-u"), timeout = 60, answer = heard(Uid))]
pub struct UserId {
    pub directory: Location,
}

#[derive(Newtype, Display, Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Uid(Count);

#[derive(Debug, thiserror::Error)]
pub enum Unidentified {
    #[error("id -u printed nothing")]
    Empty,
    #[error("id -u printed no number")]
    Unnumbered(#[from] Unnumbered),
}

impl Grammar for Uid {
    type Unread = Unidentified;

    fn parsed(printed: &Text) -> Result<Uid, Unidentified> {
        let first = Lines::from(printed).into_iter().next().ok_or(Unidentified::Empty)?;
        Ok(Uid::new(first.as_ref().parse()?))
    }
}
