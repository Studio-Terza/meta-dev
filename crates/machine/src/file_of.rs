use std::fmt::{self, Display};
use std::marker::PhantomData;

use console_ports::Argument;
use file_ports::{Location, Text};
use json_ports::Grammar;
use timer_ports::Wall;

use crate::asked::{Answered, Append, Asked, Read, Refusal, Request, Write};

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

    fn asked(&self, now: Wall) -> Vec<Asked> {
        Read::new(self.0.clone()).asked(now)
    }

    fn heard(&self, answered: &[Answered], now: Wall) -> Self::Answer {
        let FileOf(file, _) = self;
        let read = Read::new(file.clone()).heard(answered, now);
        let text = read.map_err(|said| Unparsed::Refused { file: file.clone(), said })?;
        Held::parsed(text.read()).map_err(|said| Unparsed::Unread { file: file.clone(), said })
    }
}
