use console_ports::{Answer, Argument, Exit};
use file_ports::{Joint, Text};
use github_ports::{Annotation, Level, Message};
use machine::{Answerer, Append, Driven, Ended, Played, Read, Refusal, Step, Tape, Write, Written};
use machine_derive::State;

use crate::failure::Failure;
use crate::mutants::{Census, Listed, Shards};
use crate::named::{Argued, File};
use number_ports::Count;

#[derive(Clone, Debug)]
pub struct Sweep {
    workspace: File,
    count: Count,
    carried: File,
    shards: File,
    output: File,
}

#[derive(derive_more::Display, Debug)]
#[display("mutants: every one of the workspace swept: {mutants} in {shards} shards")]
struct Told {
    mutants: Count,
    shards: Count,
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
    read: Read,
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

impl Argued for Sweep {
    fn argued(given: &[Argument]) -> Option<Sweep> {
        let [workspace, held, carried, shards, output] = given else { return None };
        held.named().map(|count| Sweep {
            workspace: File::from(workspace),
            count,
            carried: File::from(carried),
            shards: File::from(shards),
            output: File::from(output),
        })
    }
}

impl Sweep {
    pub(crate) fn played<A: Answerer>(self, tape: Tape<A>) -> Played<Result<Answer, Failure>> {
        Listing { read: Read(self.workspace.asked()), sweep: self }.driven(tape)
    }

    fn swept(&self, listed: &Text) -> Result<Swept, Failure> {
        let workspace = Listed::all(listed)?;
        let shards = Shards::planned(&workspace, self.count);
        let planned = shards.written()?;
        let output = Text::told(&shards.output()?);
        let told = Told { mutants: Count::of(&workspace), shards: shards.tally() };
        let said = [Message::told(&told), Census::of(&workspace).said()?]
            .map(|message| Annotation::new(Level::Notice, message));
        let answer = Answer::from(Exit::Clean).showing(Joint::Run.joining(said));
        Ok(Swept { planned, output, answer })
    }

    fn listing(state: Listing, read: Result<Text, Refusal>) -> Step<Filing, Result<Answer, Failure>> {
        let Listing { sweep, .. } = state;
        let listed = read.map_err(|said| Failure::Unreadable { path: sweep.workspace.clone(), said });
        match listed.and_then(|text| sweep.swept(&text)) {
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
                let write = Write(sweep.carried.asked(), Text::default());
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
