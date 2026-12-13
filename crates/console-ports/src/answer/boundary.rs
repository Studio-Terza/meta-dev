use std::fmt::Display;
use std::io::Write;
use std::process::ExitCode;

use invariants::Ignoring;
use newtype_derive::Serialize;
use port_derive::{Ask, Op};

use super::ignored::Ignored;

#[derive(Serialize, Op, Ask, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[ask(Answer = std::io::Result<crate::Said>)]
pub struct Shown(String);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Complaint(String);

#[derive(Clone, Debug)]
pub struct Answer {
    shown: Shown,
    complaint: Complaint,
    code: ExitCode,
}

impl Answer {
    #[must_use]
    pub fn new(code: ExitCode) -> Answer {
        Answer { shown: Shown::default(), complaint: Complaint::default(), code }
    }

    #[must_use]
    pub fn reported<Outcome, Failure: Display>(result: Result<Outcome, Failure>) -> Answer {
        Answer::answered(result.map(|_outcome| Answer::new(ExitCode::SUCCESS)))
    }

    #[must_use]
    pub fn answered<Failure: Display>(result: Result<Answer, Failure>) -> Answer {
        match result {
            Ok(answer) => answer,
            Err(failure) => Answer::complained(ExitCode::FAILURE, format_args!("{failure}\n")),
        }
    }

    #[must_use]
    pub fn showing(self, text: impl Display) -> Answer {
        Answer { shown: Shown(format!("{}{text}", self.shown.0)), ..self }
    }

    #[must_use]
    pub fn complained(code: ExitCode, complaint: impl Display) -> Answer {
        Answer { shown: Shown::default(), complaint: Complaint(complaint.to_string()), code }
    }

    pub fn made<'held, Held>(
        &'held self,
        built: impl FnOnce(&'held Shown, &'held Complaint, ExitCode) -> Held,
    ) -> Held {
        built(&self.shown, &self.complaint, self.code)
    }

    #[must_use]
    pub fn written(self, out: &mut impl Write, err: &mut impl Write) -> Answer {
        let written = out.write_all(self.shown.0.as_bytes()).and_then(|()| err.write_all(self.complaint.0.as_bytes()));
        written.ignoring(Ignored::Unwritable).map_or_else(|| Answer::new(ExitCode::FAILURE), |()| self)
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
