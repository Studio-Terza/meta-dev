use std::process::ExitCode;

use console_ports::{Answer, Argument};
use github_ports::{Annotation, Level, Message, StepOutput};
use machine::{Asking, Ended, FileOf, Request, State, Step, Write, Written};
use machine_derive::Asking;
use newtype::{Newtype, Wrapping};
use pipeline::Measure;

use crate::failure::Failure;
use crate::mutants::{Census, Mutants, Shards, Unselected};
use crate::named::{Count, Filed, Word};
use crate::writing::Writing;

#[derive(Asking, Debug)]
pub(crate) struct Sweep {
    #[asks]
    workspace: Vec<FileOf<Mutants>>,
    count: Count,
    carried: FileOf<Unselected>,
    shards: FileOf<Shards>,
    output: FileOf<StepOutput>,
}

#[derive(Asking, Debug)]
pub(crate) struct Filing {
    #[asks]
    write: Write,
    writing: Writing,
}

impl TryFrom<&[Argument]> for Sweep {
    type Error = Failure;

    fn try_from(given: &[Argument]) -> Result<Sweep, Failure> {
        let [workspace, count, carried, shards, output] = given else { return Err(Failure::Usage) };
        Ok(Sweep {
            workspace: vec![workspace.into()],
            count: Word::spelled(count).map(Count::new).ok_or(Failure::Usage)?,
            carried: carried.into(),
            shards: shards.into(),
            output: output.into(),
        })
    }
}

impl Sweep {
    const SWEPT: &'static str = "mutants: every one of the workspace swept";

    fn swept(self, listed: <<Sweep as Asking>::Asks as Request>::Answer) -> Result<Filing, Failure> {
        let workspace = Mutants::total(listed.into_iter().collect::<Result<Vec<Mutants>, _>>()?);
        let shards = Shards::planned(&workspace, self.count);
        let swept = format!("{}: {} in {} shards", Sweep::SWEPT, workspace.tally().inner(), shards.tally().inner());
        let [told, counted] =
            [Message::new(swept), Census::of(&workspace).said()?].map(|said| Annotation::new(Level::Notice, said));
        let writing = Writing::answering(Answer::new(ExitCode::SUCCESS).showing(told).showing(counted))
            .writing(self.carried.write(&Unselected::default())?)
            .appending(self.output.append(&shards.output()?)?);
        Ok(Filing { write: self.shards.write(&shards)?, writing })
    }
}

impl State for Sweep {
    type Next = Step<Filing, Result<Answer, Failure>>;

    fn next(self, read: <Self::Asks as Request>::Answer) -> Step<Filing, Result<Answer, Failure>> {
        match self.swept(read) {
            Ok(filing) => Step::Next(filing),
            Err(failure) => Step::Ended(Ended::new(Err(failure))),
        }
    }
}

impl State for Filing {
    type Next = Step<Writing, Result<Answer, Failure>>;

    fn next(self, written: <Self::Asks as Request>::Answer) -> Step<Writing, Result<Answer, Failure>> {
        let Filing { write, writing } = self;
        match written {
            Ok(Written) => Step::Next(writing),
            Err(said) => {
                Step::Ended(Ended::new(Err(Failure::Unwritable { path: Filed::new(write.to_string()), said })))
            }
        }
    }
}
