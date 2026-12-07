use std::fmt::Debug;

use console_ports::Answer;
use file_ports::Text;
use machine::{Answerer, Append, Driven, Ended, Played, Read, Refusal, Step, Tape, Write, Written, steps};

use crate::failure::Failure;
use crate::named::File;

#[derive(Debug)]
pub(crate) struct Transform<Command, Texts> {
    command: Command,
    inputs: Vec<File>,
    judge: fn(&Command, Texts) -> Result<Outputs, Failure>,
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

impl<Command: Debug, Texts: TryFrom<Vec<Text>> + Debug> Transform<Command, Texts> {
    pub(crate) fn new(
        command: Command,
        inputs: Vec<File>,
        judge: fn(&Command, Texts) -> Result<Outputs, Failure>,
    ) -> Transform<Command, Texts> {
        Transform { command, inputs, judge }
    }

    pub(crate) fn played<A: Answerer>(self, tape: Tape<A>) -> Played<Result<Answer, Failure>> {
        Reading { reads: File::reads(&self.inputs), transform: self }.driven(tape)
    }
}

#[steps]
impl Outputs {
    #[asks(reads: Vec<Read>)]
    fn reading<Command: Debug, Texts: TryFrom<Vec<Text>> + Debug>(
        transform: Transform<Command, Texts>,
        read: Vec<Result<Text, Refusal>>,
    ) -> Step<Writing, Result<Answer, Failure>> {
        let Transform { command, inputs, judge } = transform;
        match File::texts::<Texts>(inputs, read).and_then(|texts| judge(&command, texts)) {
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
        match Outputs::filed(files, wrote) {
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
        Ended(Outputs::filed(files, appended).map(|_written| answer))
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

    fn filed(files: Vec<File>, answered: Vec<Result<Written, Refusal>>) -> Result<Vec<Written>, Failure> {
        let each =
            files.into_iter().zip(answered).map(|(path, done)| done.map_err(|said| Failure::Unwritable { path, said }));
        each.collect()
    }
}
