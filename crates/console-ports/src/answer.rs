use std::fmt::Display;
use std::io::Write;

use file_ports::{Fault, Text};
use newtype_derive::{Display, Measure, Serialize};
use port_derive::{Ask, Op};

use crate::Exit;

#[derive(Serialize, Display, Op, Ask, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[ask(Answer = Result<Flushed, Fault>)]
pub struct Shown(Text);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flushed;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub shown: Shown,
    pub complaint: Text,
    pub code: Exit,
}

#[derive(Measure, Clone, Debug, Default, PartialEq, Eq)]
pub struct Told {
    pub shown: Vec<Text>,
    pub complaints: Vec<Text>,
}

impl From<Exit> for Answer {
    fn from(code: Exit) -> Answer {
        Answer { shown: Shown::default(), complaint: Text::default(), code }
    }
}

impl From<Told> for Answer {
    fn from(told: Told) -> Answer {
        let ended = |lines: &[Text]| Text::default().separating(lines.iter().flat_map(|line| [line.as_ref(), "\n"]));
        let code = if told.complaints.is_empty() { Exit::Clean } else { Exit::Failed };
        Answer { shown: Shown(ended(&told.shown)), complaint: ended(&told.complaints), code }
    }
}

impl<Failure: Display> From<Result<Answer, Failure>> for Answer {
    fn from(result: Result<Answer, Failure>) -> Answer {
        match result {
            Ok(answer) => answer,
            Err(failure) => Answer::from(Told { complaints: vec![Text::told(&failure)], ..Told::default() }),
        }
    }
}

impl Answer {
    #[must_use]
    pub fn showing(self, text: impl Display) -> Answer {
        Answer { shown: Shown::said(format_args!("{}{text}", self.shown)), ..self }
    }

    pub fn written(&self, out: &mut impl Write, err: &mut impl Write) -> Result<Flushed, Fault> {
        write!(out, "{}", self.shown)?;
        write!(err, "{}", self.complaint)?;
        Ok(Flushed)
    }
}

impl Shown {
    #[must_use]
    pub fn said(text: impl Display) -> Shown {
        Shown(Text::told(&text))
    }
}
