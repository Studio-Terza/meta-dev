use std::fmt::{self, Display};
use std::marker::PhantomData;
use std::str::FromStr;

use console_ports::Argument;
use file_ports::{Location, Naming, Size, Text};
use json_ports::{Grammar, Provenance};

use crate::asked::{Read, ReadFrom, Refusal, Request, Write};
use crate::state::Answerer;

#[derive(Debug)]
pub struct FileOf<Held>(Location, PhantomData<fn() -> Held>);

#[derive(Debug)]
pub struct List<Held> {
    directory: Location,
    extension: Location,
    held: PhantomData<fn() -> Held>,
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

impl<Held> FileOf<Held> {
    #[must_use]
    pub fn called<Name: FromStr + Provenance>(&self, naming: Naming) -> Option<Name> {
        self.0.called(naming)
    }

    #[must_use]
    pub fn after(&self, from: Size) -> ReadFrom {
        ReadFrom::new(self.0.clone(), from)
    }
}

impl<Held> List<Held> {
    #[must_use]
    pub fn new(directory: Location, extension: Location) -> List<Held> {
        List { directory, extension, held: PhantomData }
    }
}

impl<Held> Request for List<Held> {
    type Answer = Vec<FileOf<Held>>;

    fn answer(&self, answers: &impl Answerer) -> Result<Vec<FileOf<Held>>, Refusal> {
        let extended = |file: &FileOf<Held>| file.0.name(Naming::Extension).as_ref() == Some(&self.extension);
        Ok(answers.listed(&self.directory)?.into_iter().filter(extended).collect())
    }
}

impl<Held: Display> FileOf<Held> {
    pub fn write(&self, held: &Held) -> Result<Write, fmt::Error> {
        let mut text = String::new();
        fmt::write(&mut text, format_args!("{held}"))?;
        Ok(Write::new(self.0.clone(), Text::new(text)))
    }
}

impl<Held: Grammar<Err: Display>> Request for FileOf<Held> {
    type Answer = Held;

    fn answer(&self, answers: &impl Answerer) -> Result<Held, Refusal> {
        let read = Read::new(self.0.clone()).answer(answers)?;
        read.parsed().map_err(|unread| Refusal::said(format_args!("{self}: {unread}")))
    }
}
