use std::process::ExitCode;

use console_ports::{Answer, Shown};
use file_ports::Text;
use github_ports::{Annotation, Level, Message};
use machine::{Answerer, Append, Driven, Ended, Played, Read, Refusal, State, Step, Tape, Written};
use newtype::Wrapping;

use crate::cone::Metadata;
use crate::failure::Failure;
use crate::mutants::{Listed, Shards};
use crate::named::File;

#[derive(Clone, Debug)]
pub struct Sweep {
    workspace: File,
    head: File,
    output: File,
}

#[derive(Debug)]
struct Swept {
    output: Text,
    answer: Answer,
}

#[derive(State, Debug)]
#[state(Next = Step<Telling, Result<Answer, Failure>>, by = Sweep::listing)]
struct Listing {
    #[asks]
    reads: Vec<Read>,
    sweep: Sweep,
}

#[derive(State, Debug)]
#[state(Next = Ended<Result<Answer, Failure>>, by = Sweep::telling)]
struct Telling {
    #[asks]
    append: Append,
    sweep: Sweep,
    answer: Answer,
}

impl Sweep {
    const SWEPT: &'static str = "mutants: every one of the workspace swept";

    pub(crate) fn new([workspace, head, output]: [File; 3]) -> Sweep {
        Sweep { workspace, head, output }
    }

    pub(crate) fn played<A: Answerer>(self, tape: Tape<A>) -> Played<Result<Answer, Failure>> {
        Listing { reads: File::reads(&self.inputs()), sweep: self }.driven(tape)
    }

    fn inputs(&self) -> [File; 2] {
        [self.workspace.clone(), self.head.clone()]
    }

    fn swept([listed, head]: [Text; 2]) -> Result<Swept, Failure> {
        let workspace = Listed::all(&listed)?;
        let metadata = Metadata::read(&head)?;
        let shards = Shards::planned(&workspace, &metadata.seers());
        let output = Text::new(Shown::said(shards.output()?).read().to_owned());
        let swept = format!("{}: {} in {} shards", Sweep::SWEPT, workspace.len(), shards.tally().inner());
        let answer = Answer::new(ExitCode::SUCCESS).showing(Annotation::new(Level::Notice, Message::new(swept)));
        Ok(Swept { output, answer })
    }

    fn listing(state: Listing, read: Vec<Result<Text, Refusal>>) -> Step<Telling, Result<Answer, Failure>> {
        let Listing { sweep, .. } = state;
        match File::texts(sweep.inputs(), read).and_then(Sweep::swept) {
            Ok(Swept { output, answer }) => {
                let append = Append(sweep.output.asked(), output);
                Step::Next(Telling { append, sweep, answer })
            }
            Err(failure) => Step::Ended(Ended(Err(failure))),
        }
    }

    fn telling(state: Telling, appended: Result<Written, Refusal>) -> Ended<Result<Answer, Failure>> {
        let Telling { sweep, answer, .. } = state;
        Ended(appended.map(|Written| answer).map_err(|said| Failure::Unwritable { path: sweep.output, said }))
    }
}
