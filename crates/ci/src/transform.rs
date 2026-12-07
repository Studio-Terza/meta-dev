use std::fmt::Debug;

use console_ports::Answer;
use file_ports::Text;
use machine::{Answerer, Append, Driven, Ended, Played, Read, Refusal, Step, Tape, Write, Written, steps};

use crate::failure::Failure;
use crate::named::File;

pub(crate) trait Transform: Debug + Sized {
    type Texts: TryFrom<Vec<Text>>;

    fn inputs(&self) -> Vec<File>;

    fn judged(&self, texts: Self::Texts) -> Result<Outputs, Failure>;

    fn played<A: Answerer>(self, tape: Tape<A>) -> Played<Result<Answer, Failure>> {
        Reading { reads: File::reads(&self.inputs()), transform: self }.driven(tape)
    }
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

#[derive(Debug)]
pub(crate) struct Transforming;

#[steps]
impl Transforming {
    #[asks(reads: Vec<Read>)]
    fn reading<T: Transform>(
        transform: &T,
        read: Vec<Result<Text, Refusal>>,
    ) -> Step<Writing, Result<Answer, Failure>> {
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

    #[asks(writes: Vec<Write>)]
    fn writing(
        files: Vec<File>,
        appended: Vec<Output>,
        answer: Answer,
        wrote: Vec<Result<Written, Refusal>>,
    ) -> Step<Appending, Result<Answer, Failure>> {
        match Transforming::filed(files, wrote) {
            Ok(_written) => Step::Next(Appending {
                appends: appended.iter().map(|output| Append(output.file.asked(), output.text.clone())).collect(),
                files: appended.into_iter().map(|output| output.file).collect(),
                answer,
            }),
            Err(failure) => Step::Ended(Ended(Err(failure))),
        }
    }

    #[asks(appends: Vec<Append>)]
    fn appending(
        files: Vec<File>,
        answer: Answer,
        appended: Vec<Result<Written, Refusal>>,
    ) -> Ended<Result<Answer, Failure>> {
        Ended(Transforming::filed(files, appended).map(|_written| answer))
    }

    fn filed(files: Vec<File>, answered: Vec<Result<Written, Refusal>>) -> Result<Vec<Written>, Failure> {
        let each =
            files.into_iter().zip(answered).map(|(path, done)| done.map_err(|said| Failure::Unwritable { path, said }));
        each.collect()
    }
}

impl Outputs {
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
