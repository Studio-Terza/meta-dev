use std::marker::PhantomData;

use json_ports::Grammar;
use timer_ports::Wall;

use crate::asked::{Answered, Asked, File, Read, Refusal, Request};

#[derive(Debug)]
pub struct Parse<Parsed>(pub File, pub PhantomData<Parsed>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unparsed<Unread> {
    Refused { file: File, said: Refusal },
    Unread { file: File, said: Unread },
}

impl<Parsed> From<File> for Parse<Parsed> {
    fn from(file: File) -> Parse<Parsed> {
        Parse(file, PhantomData)
    }
}

impl<Parsed> Clone for Parse<Parsed> {
    fn clone(&self) -> Parse<Parsed> {
        Parse::from(self.0.clone())
    }
}

impl<Parsed: Grammar> Request for Parse<Parsed> {
    type Answer = Result<Parsed, Unparsed<Parsed::Unread>>;

    fn asked(&self, now: Wall) -> Asked {
        Read(self.0.clone()).asked(now)
    }

    fn heard(&self, answered: &Answered, now: Wall) -> Self::Answer {
        let Parse(file, _) = self;
        let read = Read(file.clone()).heard(answered, now);
        let text = read.map_err(|said| Unparsed::Refused { file: file.clone(), said })?;
        Parsed::parsed(text.read()).map_err(|said| Unparsed::Unread { file: file.clone(), said })
    }
}
