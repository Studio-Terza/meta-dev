use std::fmt::Display;
use std::io::{self, Write};
use std::process::ExitCode;

use newtype_derive::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, newtype_derive::Display, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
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

    pub fn written(&self, out: &mut impl Write, err: &mut impl Write) -> io::Result<ExitCode> {
        out.write_all(self.shown.0.as_bytes())?;
        err.write_all(self.complaint.as_bytes())?;
        Ok(match self.code {
            Code::Passed => ExitCode::SUCCESS,
            Code::Failed => ExitCode::FAILURE,
        })
    }
}

impl From<Shown> for Answer {
    fn from(shown: Shown) -> Answer {
        Answer { shown, ..Answer::new(Code::Passed) }
    }
}

impl Shown {
    #[must_use]
    pub fn said(text: impl Display) -> Shown {
        Shown(text.to_string())
    }
}
