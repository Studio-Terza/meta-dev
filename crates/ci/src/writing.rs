use console_ports::Answer;
use machine::{Append, Ended, File, Refusal, Request, State, Step, Write, Written};
use machine_derive::Asking;

use crate::failure::Failure;

#[derive(Asking, Debug)]
pub(crate) struct Writing {
    #[asks]
    pub writes: Vec<Write>,
    pub appends: Vec<Append>,
    pub answer: Answer,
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
        match Writing::filed(writes.into_iter().map(|Write(file, _text)| file), wrote) {
            Ok(_written) => Step::Next(Appending { appends, answer }),
            Err(failure) => Step::Ended(Ended(Err(failure))),
        }
    }
}

impl State for Appending {
    type Next = Ended<Result<Answer, Failure>>;

    fn next(self, appended: <Self::Asks as Request>::Answer) -> Ended<Result<Answer, Failure>> {
        let Appending { appends, answer } = self;
        Ended(Writing::filed(appends.into_iter().map(|Append(file, _text)| file), appended).map(|_written| answer))
    }
}

impl Writing {
    fn filed(
        files: impl Iterator<Item = File>,
        answered: Vec<Result<Written, Refusal>>,
    ) -> Result<Vec<Written>, Failure> {
        files.zip(answered).map(|(path, done)| done.map_err(|said| Failure::Unwritable { path, said })).collect()
    }
}
