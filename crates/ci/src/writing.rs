use std::fmt::Display;

use console_ports::Answer;
use machine::{Append, Ended, Refusal, Request, State, Step, Write, Written};
use machine_derive::Asking;
use newtype::Newtype;

use crate::failure::Failure;
use crate::named::Filed;

#[derive(Asking, Debug)]
pub(crate) struct Writing {
    #[asks]
    writes: Vec<Write>,
    appends: Vec<Append>,
    answer: Answer,
}

#[derive(Asking, Debug)]
pub(crate) struct Appending {
    #[asks]
    appends: Vec<Append>,
    answer: Answer,
}

impl State for Writing {
    type Next = Step<Appending, Result<Answer, Failure>>;

    fn next(self, wrote: <Self::Asks as Request>::Answer) -> Step<Appending, Result<Answer, Failure>> {
        let Writing { writes, appends, answer } = self;
        match Writing::filed(&writes, wrote) {
            Ok(_written) => Step::Next(Appending { appends, answer }),
            Err(failure) => Step::Ended(Ended::new(Err(failure))),
        }
    }
}

impl State for Appending {
    type Next = Ended<Result<Answer, Failure>>;

    fn next(self, appended: <Self::Asks as Request>::Answer) -> Ended<Result<Answer, Failure>> {
        let Appending { appends, answer } = self;
        Ended::new(Writing::filed(&appends, appended).map(|_written| answer))
    }
}

impl Writing {
    pub(crate) fn answering(answer: Answer) -> Writing {
        Writing { writes: Vec::new(), appends: Vec::new(), answer }
    }

    pub(crate) fn writing(self, write: Write) -> Writing {
        Writing { writes: self.writes.into_iter().chain([write]).collect(), ..self }
    }

    pub(crate) fn appending(self, append: Append) -> Writing {
        Writing { appends: self.appends.into_iter().chain([append]).collect(), ..self }
    }

    fn filed(asked: &[impl Display], answered: Vec<Result<Written, Refusal>>) -> Result<Vec<Written>, Failure> {
        let paired = asked.iter().zip(answered);
        paired
            .map(|(file, done)| done.map_err(|said| Failure::Unwritable { path: Filed::new(file.to_string()), said }))
            .collect()
    }
}
