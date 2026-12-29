use std::fmt::Display;
use std::marker::PhantomData;

use file_ports::Text;
use json_ports::Grammar;
use timer_ports::Wall;

use crate::asked::{Answered, Append, Asked, File, Read, Refusal, Request, Write};

#[derive(Debug)]
pub struct FileOf<Held>(pub File, pub PhantomData<Held>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unparsed<Unread> {
    Refused { file: File, said: Refusal },
    Unread { file: File, said: Unread },
}

impl<Held, Named: Into<File>> From<Named> for FileOf<Held> {
    fn from(named: Named) -> FileOf<Held> {
        FileOf(named.into(), PhantomData)
    }
}

impl<Held> Clone for FileOf<Held> {
    fn clone(&self) -> FileOf<Held> {
        FileOf::from(self.0.clone())
    }
}

impl<Held: Display> FileOf<Held> {
    pub fn write(&self, held: &Held) -> Write {
        Write(self.0.clone(), Text::new(held.to_string()))
    }

    pub fn append(&self, held: &Held) -> Append {
        Append(self.0.clone(), Text::new(held.to_string()))
    }
}

impl<Held: Grammar> Request for FileOf<Held> {
    type Answer = Result<Held, Unparsed<Held::Unread>>;

    fn asked(&self, now: Wall) -> Asked {
        Read(self.0.clone()).asked(now)
    }

    fn heard(&self, answered: &Answered, now: Wall) -> Self::Answer {
        let FileOf(file, _) = self;
        let read = Read(file.clone()).heard(answered, now);
        let text = read.map_err(|said| Unparsed::Refused { file: file.clone(), said })?;
        Held::parsed(text.read()).map_err(|said| Unparsed::Unread { file: file.clone(), said })
    }
}
