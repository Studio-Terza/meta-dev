use std::fmt::{self, Display};
use std::io::Write;
use std::process::ExitCode;

use invariants::Ignoring;
use newtype_derive::Serialize;
use port_derive::{Ask, Op};

use super::ignored::Ignored;

#[derive(Serialize, Op, Ask, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[ask(Answer = std::io::Result<crate::Said>)]
pub struct Shown(String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    Passed,
    Failed,
}

#[derive(Clone, Debug)]
pub struct Answer {
    shown: Shown,
    complaint: String,
    code: Code,
}

impl Answer {
    #[must_use]
    pub fn new(code: Code) -> Answer {
        Answer { shown: Shown::default(), complaint: String::new(), code }
    }

    #[must_use]
    pub fn reported<Outcome, Failure: Display>(result: Result<Outcome, Failure>) -> Answer {
        Answer::answered(result.map(|_outcome| Answer::new(Code::Passed)))
    }

    #[must_use]
    pub fn answered<Failure: Display>(result: Result<Answer, Failure>) -> Answer {
        match result {
            Ok(answer) => answer,
            Err(failure) => Answer::complained(format_args!("{failure}\n")),
        }
    }

    #[must_use]
    pub fn showing(self, text: impl Display) -> Answer {
        Answer { shown: Shown(format!("{}{text}", self.shown.0)), ..self }
    }

    #[must_use]
    pub fn complained(complaint: impl Display) -> Answer {
        Answer { shown: Shown::default(), complaint: complaint.to_string(), code: Code::Failed }
    }

    pub fn written(&self, out: &mut impl Write, err: &mut impl Write) -> ExitCode {
        let written = out.write_all(self.shown.0.as_bytes()).and_then(|()| err.write_all(self.complaint.as_bytes()));
        match (written.ignoring(Ignored::Unwritable), self.code) {
            (Some(()), Code::Passed) => ExitCode::SUCCESS,
            (Some(()), Code::Failed) | (None, _) => ExitCode::FAILURE,
        }
    }
}

impl Shown {
    #[must_use]
    pub fn said(text: impl Display) -> Shown {
        Shown(text.to_string())
    }
}

impl Display for Shown {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
