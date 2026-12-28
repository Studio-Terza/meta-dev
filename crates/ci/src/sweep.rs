use std::process::ExitCode;

use console_ports::{Answer, Shown};
use file_ports::Text;
use github_ports::{Annotation, Level, Message};
use machine::{Append, Ended, Read, Request, State, Step, Write, Written};
use machine_derive::Asking;
use newtype::Wrapping;

use crate::failure::Failure;
use crate::mutants::{Census, Listed, Shards};
use crate::named::{Count, File};

#[derive(Asking, Debug)]
pub(crate) struct Sweep {
    #[asks]
    reads: Vec<Read>,
    workspace: File,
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

#[derive(Asking, Debug)]
pub(crate) struct Filing {
    #[asks]
    write: Write,
    append: Append,
    sweep: Sweep,
    answer: Answer,
}

#[derive(Asking, Debug)]
pub(crate) struct Carrying {
    #[asks]
    write: Write,
    append: Append,
    sweep: Sweep,
    answer: Answer,
}

#[derive(Asking, Debug)]
pub(crate) struct Telling {
    #[asks]
    append: Append,
    sweep: Sweep,
    answer: Answer,
}

impl Sweep {
    const SWEPT: &'static str = "mutants: every one of the workspace swept";

    pub(crate) fn new(workspace: File, count: Count, [carried, shards, output]: [File; 3]) -> Sweep {
        Sweep { reads: vec![Read(workspace.asked())], workspace, count, carried, shards, output }
    }

    fn swept([listed]: [Text; 1], count: Count) -> Result<Swept, Failure> {
        let workspace = Listed::all(&listed)?;
        let shards = Shards::planned(&workspace, count);
        let planned = shards.written()?;
        let output = Text::new(Shown::said(shards.output()?).read().to_owned());
        let swept = format!("{}: {} in {} shards", Sweep::SWEPT, workspace.len(), shards.tally().inner());
        let [told, counted] =
            [Message::new(swept), Census::of(&workspace).said()?].map(|said| Annotation::new(Level::Notice, said));
        let answer = Answer::new(ExitCode::SUCCESS).showing(told).showing(counted);
        Ok(Swept { planned, output, answer })
    }
}

impl State for Sweep {
    type Next = Step<Filing, Result<Answer, Failure>>;

    fn next(self, read: <Self::Asks as Request>::Answer) -> Step<Filing, Result<Answer, Failure>> {
        let listed = File::texts([self.workspace.clone()], read);
        match listed.and_then(|texts| Sweep::swept(texts, self.count)) {
            Ok(Swept { planned, output, answer }) => {
                let write = Write(self.shards.asked(), planned);
                let append = Append(self.output.asked(), output);
                Step::Next(Filing { write, append, sweep: self, answer })
            }
            Err(failure) => Step::Ended(Ended(Err(failure))),
        }
    }
}

impl State for Filing {
    type Next = Step<Carrying, Result<Answer, Failure>>;

    fn next(self, written: <Self::Asks as Request>::Answer) -> Step<Carrying, Result<Answer, Failure>> {
        let Filing { append, sweep, answer, .. } = self;
        match written {
            Ok(Written) => {
                let write = Write(sweep.carried.asked(), Text::new(String::new()));
                Step::Next(Carrying { write, append, sweep, answer })
            }
            Err(said) => Step::Ended(Ended(Err(Failure::Unwritable { path: sweep.shards, said }))),
        }
    }
}

impl State for Carrying {
    type Next = Step<Telling, Result<Answer, Failure>>;

    fn next(self, written: <Self::Asks as Request>::Answer) -> Step<Telling, Result<Answer, Failure>> {
        let Carrying { append, sweep, answer, .. } = self;
        match written {
            Ok(Written) => Step::Next(Telling { append, sweep, answer }),
            Err(said) => Step::Ended(Ended(Err(Failure::Unwritable { path: sweep.carried, said }))),
        }
    }
}

impl State for Telling {
    type Next = Ended<Result<Answer, Failure>>;

    fn next(self, appended: <Self::Asks as Request>::Answer) -> Ended<Result<Answer, Failure>> {
        let Telling { sweep, answer, .. } = self;
        Ended(appended.map(|Written| answer).map_err(|said| Failure::Unwritable { path: sweep.output, said }))
    }
}
