use std::process::ExitCode;

use console_ports::{Answer, Shown};
use file_ports::Text;
use github_ports::{Annotation, Level, Message};
use machine::{Answerer, Append, Driven, Ended, Played, Read, Refusal, State, Step, Tape, Write, Written};
use newtype::Wrapping;

use crate::cone::Metadata;
use crate::failure::Failure;
use crate::mutants::{Listed, Shards};
use crate::named::{Count, File};

#[derive(Clone, Debug)]
pub struct Sweep {
    workspace: File,
    head: File,
    count: Count,
    carried: File,
    shards: File,
    output: File,
}

#[derive(Debug)]
struct Swept {
    planned: Text,
    output: Text,
    answer: Answer,
}

#[derive(State, Debug)]
#[state(Next = Step<Filing, Result<Answer, Failure>>, by = Sweep::listing)]
struct Listing {
    #[asks]
    reads: Vec<Read>,
    sweep: Sweep,
}

#[derive(State, Debug)]
#[state(Next = Step<Carrying, Result<Answer, Failure>>, by = Sweep::filing)]
struct Filing {
    #[asks]
    write: Write,
    append: Append,
    sweep: Sweep,
    answer: Answer,
}

#[derive(State, Debug)]
#[state(Next = Step<Telling, Result<Answer, Failure>>, by = Sweep::carrying)]
struct Carrying {
    #[asks]
    write: Write,
    append: Append,
    sweep: Sweep,
    answer: Answer,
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

    pub(crate) fn new([workspace, head]: [File; 2], count: Count, [carried, shards, output]: [File; 3]) -> Sweep {
        Sweep { workspace, head, count, carried, shards, output }
    }

    pub(crate) fn played<A: Answerer>(self, tape: Tape<A>) -> Played<Result<Answer, Failure>> {
        Listing { reads: File::reads(&self.inputs()), sweep: self }.driven(tape)
    }

    fn inputs(&self) -> [File; 2] {
        [self.workspace.clone(), self.head.clone()]
    }

    fn swept([listed, head]: [Text; 2], count: Count) -> Result<Swept, Failure> {
        let workspace = Listed::all(&listed)?;
        let metadata = Metadata::read(&head)?;
        let shards = Shards::planned(&workspace, &metadata.seers(), count);
        let planned = shards.written()?;
        let output = Text::new(Shown::said(shards.output()?).read().to_owned());
        let swept = format!("{}: {} in {} shards", Sweep::SWEPT, workspace.len(), shards.tally().inner());
        let answer = Answer::new(ExitCode::SUCCESS).showing(Annotation::new(Level::Notice, Message::new(swept)));
        Ok(Swept { planned, output, answer })
    }

    fn listing(state: Listing, read: Vec<Result<Text, Refusal>>) -> Step<Filing, Result<Answer, Failure>> {
        let Listing { sweep, .. } = state;
        let count = sweep.count;
        match File::texts(sweep.inputs(), read).and_then(|texts| Sweep::swept(texts, count)) {
            Ok(Swept { planned, output, answer }) => {
                let write = Write(sweep.shards.asked(), planned);
                let append = Append(sweep.output.asked(), output);
                Step::Next(Filing { write, append, sweep, answer })
            }
            Err(failure) => Step::Ended(Ended(Err(failure))),
        }
    }

    fn filing(state: Filing, written: Result<Written, Refusal>) -> Step<Carrying, Result<Answer, Failure>> {
        let Filing { append, sweep, answer, .. } = state;
        match written {
            Ok(Written) => {
                let write = Write(sweep.carried.asked(), Text::new(String::new()));
                Step::Next(Carrying { write, append, sweep, answer })
            }
            Err(said) => Step::Ended(Ended(Err(Failure::Unwritable { path: sweep.shards, said }))),
        }
    }

    fn carrying(state: Carrying, written: Result<Written, Refusal>) -> Step<Telling, Result<Answer, Failure>> {
        let Carrying { append, sweep, answer, .. } = state;
        match written {
            Ok(Written) => Step::Next(Telling { append, sweep, answer }),
            Err(said) => Step::Ended(Ended(Err(Failure::Unwritable { path: sweep.carried, said }))),
        }
    }

    fn telling(state: Telling, appended: Result<Written, Refusal>) -> Ended<Result<Answer, Failure>> {
        let Telling { sweep, answer, .. } = state;
        Ended(appended.map(|Written| answer).map_err(|said| Failure::Unwritable { path: sweep.output, said }))
    }
}
