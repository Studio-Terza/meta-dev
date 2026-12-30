use std::fmt::{self, Display};
use std::marker::PhantomData;

use console_ports::Argument;
use file_ports::{Location, Text};
use json_ports::Grammar;
use timer_ports::Wall;

use crate::asked::{Append, Read, Refusal, Request, Write};
use crate::state::{Answerer, Exhausted};

#[derive(Debug)]
pub struct FileOf<Held>(Location, PhantomData<fn() -> Held>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unparsed<Unread> {
    Refused { file: Location, said: Refusal },
    Unread { file: Location, said: Unread },
}

impl<Held> From<Location> for FileOf<Held> {
    fn from(file: Location) -> FileOf<Held> {
        FileOf(file, PhantomData)
    }
}

impl<Held> From<&Argument> for FileOf<Held> {
    fn from(argument: &Argument) -> FileOf<Held> {
        FileOf::from(Location::from(argument))
    }
}

impl<Held> Clone for FileOf<Held> {
    fn clone(&self) -> FileOf<Held> {
        FileOf::from(self.0.clone())
    }
}

impl<Held> Display for FileOf<Held> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0.display())
    }
}

impl<Held: Display> FileOf<Held> {
    pub fn write(&self, held: &Held) -> Result<Write, fmt::Error> {
        Ok(Write::new(self.0.clone(), FileOf::text(held)?))
    }

    pub fn append(&self, held: &Held) -> Result<Append, fmt::Error> {
        Ok(Append::new(self.0.clone(), FileOf::text(held)?))
    }

    fn text(held: &Held) -> Result<Text, fmt::Error> {
        let mut text = String::new();
        fmt::write(&mut text, format_args!("{held}"))?;
        Ok(Text::new(text))
    }
}

impl<Held: Grammar> Request for FileOf<Held> {
    type Answer = Result<Held, Unparsed<Held::Unread>>;

    fn answer<A: Answerer>(&self, answers: &A, now: &mut Wall) -> Result<Self::Answer, Exhausted> {
        let FileOf(file, _) = self;
        let read = Read::new(file.clone()).answer(answers, now)?;
        let refused = read.map_err(|said| Unparsed::Refused { file: file.clone(), said });
        Ok(refused.and_then(|text| text.parsed::<Held>().map_err(|said| Unparsed::Unread { file: file.clone(), said })))
    }
}
