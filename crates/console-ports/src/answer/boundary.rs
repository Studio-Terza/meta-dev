use std::fmt::Display;
use std::io::{self, Write};

use invariants::Ignoring;
use newtype_derive::Serialize;
use port_derive::{Ask, Op};

use super::ignored::Ignored;
use crate::Exit;

#[derive(Serialize, Op, Ask, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[ask(Answer = io::Result<Flushed>)]
pub struct Shown(String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flushed;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Complaint(String);

#[derive(Clone, Debug)]
pub struct Answer {
    shown: Shown,
    complaint: Complaint,
    code: Exit,
}

impl From<Exit> for Answer {
    fn from(code: Exit) -> Answer {
        Answer { shown: Shown::default(), complaint: Complaint::default(), code }
    }
}

impl Answer {
    #[must_use]
    pub fn reported<Outcome, Failure: Display>(result: Result<Outcome, Failure>) -> Answer {
        Answer::answered(result.map(|_outcome| Answer::from(Exit::Clean)))
    }

    #[must_use]
    pub fn answered<Failure: Display>(result: Result<Answer, Failure>) -> Answer {
        match result {
            Ok(answer) => answer,
            Err(failure) => Answer { complaint: Complaint(format!("{failure}\n")), ..Answer::from(Exit::Failed) },
        }
    }

    #[must_use]
    pub fn showing(self, text: impl Display) -> Answer {
        Answer { shown: Shown(format!("{}{text}", self.shown.0)), ..self }
    }

    pub fn made<'held, Held>(&'held self, built: impl FnOnce(&'held Shown, &'held Complaint, Exit) -> Held) -> Held {
        built(&self.shown, &self.complaint, self.code)
    }

    #[must_use]
    pub fn written(self, out: &mut impl Write, err: &mut impl Write) -> Answer {
        let written = out.write_all(self.shown.0.as_bytes()).and_then(|()| err.write_all(self.complaint.0.as_bytes()));
        written.ignoring(Ignored::Unwritable).map_or_else(|| Answer::from(Exit::Failed), |()| self)
    }
}

impl Shown {
    #[must_use]
    pub fn said(text: impl Display) -> Shown {
        Shown(text.to_string())
    }
}

impl Shown {
    #[must_use]
    pub fn read(&self) -> &str {
        &self.0
    }
}

impl Complaint {
    #[must_use]
    pub fn read(&self) -> &str {
        &self.0
    }
}
