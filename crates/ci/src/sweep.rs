use std::process::ExitCode;

use console_ports::Answer;
use github_ports::{Annotation, Level, Message, StepOutput};
use machine::{Asking, Ended, FileOf, Request, State, Step, Write, Written};
use machine_derive::Asking;
use newtype::{Newtype, Wrapping};

use crate::failure::Failure;
use crate::mutants::{Census, Listed, Mutants, Shards, Unselected};
use crate::named::Count;
use crate::writing::Writing;

#[derive(Asking, Debug)]
pub(crate) struct Sweep {
    #[asks]
    pub workspace: Vec<FileOf<Mutants>>,
    pub count: Count,
    pub carried: FileOf<Unselected>,
    pub shards: FileOf<Shards>,
    pub output: FileOf<StepOutput>,
}

#[derive(Asking, Debug)]
pub(crate) struct Filing {
    #[asks]
    write: Write,
    writing: Writing,
}

impl Sweep {
    const SWEPT: &'static str = "mutants: every one of the workspace swept";

    fn swept(self, listed: <<Sweep as Asking>::Asks as Request>::Answer) -> Result<Filing, Failure> {
        let each = listed.into_iter().collect::<Result<Vec<Mutants>, _>>()?;
        let workspace: Vec<Listed> = each.into_iter().flat_map(|Mutants(mutants)| mutants).collect();
        let shards = Shards::planned(&workspace, self.count);
        let swept = format!("{}: {} in {} shards", Sweep::SWEPT, workspace.len(), shards.tally().inner());
        let [told, counted] =
            [Message::new(swept), Census::of(&workspace).said()?].map(|said| Annotation::new(Level::Notice, said));
        let writes = vec![self.carried.write(&Unselected(Vec::new()))?];
        let appends = vec![self.output.append(&shards.output()?)?];
        let answer = Answer::new(ExitCode::SUCCESS).showing(told).showing(counted);
        Ok(Filing { write: self.shards.write(&shards)?, writing: Writing { writes, appends, answer } })
    }
}

impl State for Sweep {
    type Next = Step<Filing, Result<Answer, Failure>>;

    fn next(self, read: <Self::Asks as Request>::Answer) -> Step<Filing, Result<Answer, Failure>> {
        match self.swept(read) {
            Ok(filing) => Step::Next(filing),
            Err(failure) => Step::Ended(Ended(Err(failure))),
        }
    }
}

impl State for Filing {
    type Next = Step<Writing, Result<Answer, Failure>>;

    fn next(self, written: <Self::Asks as Request>::Answer) -> Step<Writing, Result<Answer, Failure>> {
        let Filing { write: Write(path, _shards), writing } = self;
        match written {
            Ok(Written) => Step::Next(writing),
            Err(said) => Step::Ended(Ended(Err(Failure::Unwritable { path, said }))),
        }
    }
}
