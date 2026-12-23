mod log;
mod outcomes;
mod report;

pub(crate) use outcomes::Mutant;

use console_ports::{Answer, Argument, Exit};
use file_ports::{Joint, Text};
use json_ports::Json;
use machine::{Answerer, Driven, Ended, Played, Read, Refusal, Tape, Write, Written};
use machine_derive::{Driven, State};
use pipeline::Pipeline;

use crate::failure::Failure;
use crate::kills::outcomes::{Outcome, Ran};
use crate::kills::report::{Matrix, Report};
use crate::named::{Argued, File};

#[derive(Clone, Debug)]
pub struct Kills {
    report: File,
    shards: Vec<File>,
}

#[derive(Debug)]
struct KillMatrix;

#[derive(Debug)]
struct Reported {
    json: Text,
    summary: Text,
}

#[derive(Debug)]
struct Gathered {
    kills: Kills,
    ran: Vec<Ran>,
}

#[derive(Driven, Debug)]
enum Followed {
    Opening(Opening),
    Logging(Logging),
    Reporting(Reporting),
    Ended(Ended<Result<Answer, Failure>>),
}

#[derive(State, Debug)]
#[state(Next = Followed, by = Gathered::opening)]
struct Opening {
    #[asks]
    read: Read,
    directory: File,
    gathered: Gathered,
}

#[derive(State, Debug)]
#[state(Next = Followed, by = Gathered::logging)]
struct Logging {
    #[asks]
    reads: Vec<Read>,
    files: Vec<File>,
    outcomes: Vec<Outcome>,
    gathered: Gathered,
}

#[derive(State, Debug)]
#[state(Next = Ended<Result<Answer, Failure>>, by = Gathered::reporting)]
struct Reporting {
    #[asks]
    write: Write,
    file: File,
    answer: Answer,
}

impl Argued for Kills {
    fn argued(given: &[Argument]) -> Option<Kills> {
        let [report, shards @ ..] = given else { return None };
        shards.first()?;
        Some(Kills { report: File::from(report), shards: shards.iter().map(File::from).collect() })
    }
}

impl Kills {
    pub(crate) fn played<A: Answerer>(self, tape: Tape<A>) -> Played<Result<Answer, Failure>> {
        Gathered { kills: self, ran: Vec::new() }.following().driven(tape)
    }
}

impl Gathered {
    fn following(self) -> Followed {
        let Gathered { kills: Kills { report, shards }, ran } = self;
        match shards.split_first() {
            Some((directory, rest)) => Followed::Opening(Opening {
                read: Read(Outcome::listing(directory).asked()),
                directory: directory.clone(),
                gathered: Gathered { kills: Kills { report, shards: rest.to_vec() }, ran },
            }),
            None => match KillMatrix.run(ran) {
                Ok(Reported { json, summary }) => {
                    let write = Write(report.asked(), json);
                    let answer = Answer::from(Exit::Clean).showing(summary);
                    Followed::Reporting(Reporting { write, file: report, answer })
                }
                Err(failure) => Followed::Ended(Ended(Err(failure))),
            },
        }
    }

    fn opening(state: Opening, read: Result<Text, Refusal>) -> Followed {
        let Opening { directory, gathered, .. } = state;
        let path = Outcome::listing(&directory);
        let listed = match read {
            Ok(text) => Outcome::all(path, &text),
            Err(said) => Err(Failure::Unreadable { path, said }),
        };
        match listed {
            Ok(outcomes) if outcomes.is_empty() => gathered.following(),
            Ok(outcomes) => {
                let files: Vec<File> = outcomes.iter().map(|outcome| outcome.logged(&directory)).collect();
                Followed::Logging(Logging { reads: File::reads(&files), files, outcomes, gathered })
            }
            Err(failure) => Followed::Ended(Ended(Err(failure))),
        }
    }

    fn logging(state: Logging, read: Vec<Result<Text, Refusal>>) -> Followed {
        let Logging { files, outcomes, gathered, .. } = state;
        match File::texts(files, read) {
            Ok(texts) => {
                let told = outcomes.into_iter().zip(texts).map(|(outcome, text)| outcome.ran(&text));
                Gathered { ran: gathered.ran.into_iter().chain(told).collect(), ..gathered }.following()
            }
            Err(failure) => Followed::Ended(Ended(Err(failure))),
        }
    }

    fn reporting(state: Reporting, written: Result<Written, Refusal>) -> Ended<Result<Answer, Failure>> {
        let Reporting { file, answer, .. } = state;
        let answered = written.map(|Written| answer);
        Ended(answered.map_err(|said| Failure::Unwritable { path: file, said }))
    }
}

impl Pipeline for KillMatrix {
    type Unit = Ran;
    type Parsed = Matrix;
    type Measured = Report;
    type Act = Result<Reported, Failure>;

    fn parsed(&self, ran: Ran) -> Matrix {
        Matrix::from(ran)
    }

    fn measured(&self, matrix: Matrix) -> Report {
        Report::from(matrix)
    }

    fn act(&self, report: Report) -> Result<Reported, Failure> {
        let json = Json::Pretty.written(&report).map_err(Failure::Unserialized)?;
        let summary = Json::Compact.written(&report.summary()).map_err(Failure::Unserialized)?;
        Ok(Reported { json, summary: Joint::Lines.joining([summary]) })
    }
}
