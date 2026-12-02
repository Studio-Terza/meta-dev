#![deny(clippy::wildcard_enum_match_arm)]

use std::num::ParseIntError;

use dispatch_ports::{Heard, Printed};
use grammar::lines::Lines;
use newtype::{Display, Newtype};
use port_core::Request;

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[request(program = "id", words("-u"), answer = heard(Uid))]
pub struct UserId;

#[derive(Newtype, Display, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Uid(u32);

#[derive(Debug, thiserror::Error)]
pub enum Unidentified {
    #[error("id -u printed nothing")]
    Empty,
    #[error("id -u printed no number")]
    Unnumbered(#[from] ParseIntError),
}

impl Heard for Uid {
    type Unheard = Unidentified;

    fn heard(printed: &Printed) -> Result<Uid, Unidentified> {
        let first = Lines::from(printed.as_ref()).into_iter().next().ok_or(Unidentified::Empty)?;
        Ok(Uid::new(first.parse()?))
    }
}
