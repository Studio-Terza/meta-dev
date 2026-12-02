#![deny(clippy::wildcard_enum_match_arm)]

use std::num::ParseIntError;
use std::path::PathBuf;

use dispatch_ports::{Call, Command, Ran};
use grammar::lines::Lines;
use newtype::{Display, Newtype};
use port_core::Request;
use timer_ports::Deadline;

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[answer(Result<Uid, Unidentified>)]
pub struct UserId;

#[derive(Newtype, Display, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Uid(u32);

#[derive(Debug, thiserror::Error)]
pub enum Unidentified {
    #[error("id -u did not finish with output")]
    Unrun,
    #[error("id -u printed nothing")]
    Empty,
    #[error("id -u printed no number: {0}")]
    Unnumbered(#[from] ParseIntError),
}

impl UserId {
    const PROGRAM: &'static str = "id";
    const USER: &'static str = "-u";
}

impl Command for UserId {
    fn call(&self, directory: PathBuf, deadline: Deadline) -> Call {
        Call::new(UserId::PROGRAM, vec![UserId::USER.to_owned()], directory, deadline)
    }

    fn answer(ran: Option<&Ran>) -> Result<Uid, Unidentified> {
        let printed = ran.and_then(Ran::succeeded).ok_or(Unidentified::Unrun)?;
        let first = Lines::from(printed.as_ref()).into_iter().next().ok_or(Unidentified::Empty)?;
        Ok(Uid::new(first.parse()?))
    }
}
