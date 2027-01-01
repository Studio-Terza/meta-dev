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
    type Answer = Result<Vec<FileOf<Held>>, Refusal>;

    fn answer(&self, answers: &impl Answerer) -> Self::Answer {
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

impl<Held: Grammar> Request for FileOf<Held> {
    type Answer = Result<Held, Unparsed<Held::Err>>;

    fn answer(&self, answers: &impl Answerer) -> Self::Answer {
        let FileOf(file, _) = self;
        let read = Read::new(file.clone()).answer(answers);
        let refused = read.map_err(|said| Unparsed::Refused { file: file.clone(), said });
        refused.and_then(|text| text.parsed::<Held>().map_err(|said| Unparsed::Unread { file: file.clone(), said }))
    }
}
