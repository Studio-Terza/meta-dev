use std::fmt::Debug;

use console_ports::Answer;
use file_ports::Text;
use machine::{Append, Ended, Read, Refusal, Request, State, Step, Write, Written};
use machine_derive::Asking;

use crate::failure::Failure;
use crate::named::File;

pub(crate) trait Transform: Debug + Sized {
    type Texts: TryFrom<Vec<Text>>;

    fn inputs(&self) -> Vec<File>;

    fn judged(&self, texts: Self::Texts) -> Result<Outputs, Failure>;
}

#[derive(Debug)]
pub(crate) struct Outputs {
    written: Vec<Output>,
    appended: Vec<Output>,
    answer: Answer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Filing {
    Written,
    Appended,
}

#[derive(Debug)]
pub(crate) struct Output {
    file: File,
    text: Text,
}

#[derive(Asking, Debug)]
pub(crate) struct Reading<T: Transform> {
    #[asks]
    reads: Vec<Read>,
    transform: T,
}

#[derive(Asking, Debug)]
pub(crate) struct Writing {
    #[asks]
    writes: Vec<Write>,
    files: Vec<File>,
    appended: Vec<Output>,
    answer: Answer,
}

#[derive(Asking, Debug)]
pub(crate) struct Appending {
    #[asks]
    appends: Vec<Append>,
    files: Vec<File>,
    answer: Answer,
}

impl<T: Transform> From<T> for Reading<T> {
    fn from(transform: T) -> Reading<T> {
        Reading { reads: File::reads(&transform.inputs()), transform }
    }
}

impl<T: Transform> State for Reading<T> {
    type Next = Step<Writing, Result<Answer, Failure>>;

    fn next(self, read: <Self::Asks as Request>::Answer) -> Step<Writing, Result<Answer, Failure>> {
        let Reading { transform, .. } = self;
        match File::texts::<T::Texts>(transform.inputs(), read).and_then(|texts| transform.judged(texts)) {
            Ok(Outputs { written, appended, answer }) => Step::Next(Writing {
                writes: written.iter().map(|output| Write(output.file.asked(), output.text.clone())).collect(),
                files: written.into_iter().map(|output| output.file).collect(),
                appended,
                answer,
            }),
            Err(failure) => Step::Ended(Ended(Err(failure))),
        }
    }
}

impl State for Writing {
    type Next = Step<Appending, Result<Answer, Failure>>;

    fn next(self, wrote: <Self::Asks as Request>::Answer) -> Step<Appending, Result<Answer, Failure>> {
        let Writing { files, appended, answer, .. } = self;
        match Outputs::filed(files, wrote) {
            Ok(_written) => Step::Next(Appending {
                appends: appended.iter().map(|output| Append(output.file.asked(), output.text.clone())).collect(),
                files: appended.into_iter().map(|output| output.file).collect(),
                answer,
            }),
            Err(failure) => Step::Ended(Ended(Err(failure))),
        }
    }
}

impl State for Appending {
    type Next = Ended<Result<Answer, Failure>>;

    fn next(self, appended: <Self::Asks as Request>::Answer) -> Ended<Result<Answer, Failure>> {
        let Appending { files, answer, .. } = self;
        Ended(Outputs::filed(files, appended).map(|_written| answer))
    }
}

impl Outputs {
    fn filed(files: Vec<File>, answered: Vec<Result<Written, Refusal>>) -> Result<Vec<Written>, Failure> {
        let each =
            files.into_iter().zip(answered).map(|(path, done)| done.map_err(|said| Failure::Unwritable { path, said }));
        each.collect()
    }

    pub(crate) fn new(answer: Answer) -> Outputs {
        Outputs { written: Vec::new(), appended: Vec::new(), answer }
    }

    pub(crate) fn filing(self, filing: Filing, file: File, text: Text) -> Outputs {
        let added = |kept: Vec<Output>| kept.into_iter().chain([Output { file, text }]).collect();
        match filing {
            Filing::Written => Outputs { written: added(self.written), ..self },
            Filing::Appended => Outputs { appended: added(self.appended), ..self },
        }
    }
}
