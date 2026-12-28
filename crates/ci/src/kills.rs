mod log;
mod outcomes;
mod report;

pub(crate) use outcomes::Mutant;

use std::iter;
use std::process::ExitCode;

use console_ports::{Answer, Shown};
use file_ports::Text;
use json_ports::Json;
use machine::{Ended, Read, Request, State, Write, Written};
use machine_derive::{Asking, Next};
use pipeline::Pipeline;

use crate::failure::Failure;
use crate::kills::outcomes::{Outcome, Ran, Shard};
use crate::kills::report::{Matrix, Report};
use crate::named::File;

#[derive(Asking, Debug)]
pub(crate) struct Kills {
    #[asks]
    read: Read,
    file: File,
    gathered: Gathered,
}

#[derive(Debug)]
struct KillMatrix;

#[derive(Debug)]
struct Reported {
    json: Shown,
    summary: Shown,
}

#[derive(Debug)]
struct Gathered {
    report: File,
    shards: Vec<File>,
    outcomes: Vec<Outcome>,
    ran: Vec<Ran>,
}

#[derive(Next, Debug)]
pub(crate) enum Followed {
    Opening(Kills),
    Logging(Logging),
    Reporting(Reporting),
    Ended(Ended<Result<Answer, Failure>>),
}

#[derive(Asking, Debug)]
pub(crate) struct Logging {
    #[asks]
    reads: Vec<Read>,
    files: Vec<File>,
    outcomes: Vec<Outcome>,
    gathered: Gathered,
}

#[derive(Asking, Debug)]
pub(crate) struct Reporting {
    #[asks]
    write: Write,
    file: File,
    answer: Answer,
}

impl Kills {
    pub(crate) fn new(report: File, first: File, rest: impl Iterator<Item = File>) -> Kills {
        let file = Shard::listing(&first);
        let shards = iter::once(first).chain(rest).collect();
        let gathered = Gathered { report, shards, outcomes: Vec::new(), ran: Vec::new() };
        Kills { read: Read(file.asked()), file, gathered }
    }
}

impl Gathered {
    fn following(self) -> Followed {
        let Gathered { report, shards, outcomes, ran } = self;
        let current = shards.first().cloned();
        match (outcomes.is_empty(), current) {
            (false, Some(directory)) => {
                let files: Vec<File> = outcomes.iter().map(|outcome| outcome.log(&directory)).collect();
                Followed::Logging(Logging {
                    reads: File::reads(&files),
                    files,
                    outcomes,
                    gathered: Gathered { report, shards, outcomes: Vec::new(), ran },
                })
            }
            (true, Some(directory)) => {
                let file = Shard::listing(&directory);
                let read = Read(file.asked());
                Followed::Opening(Kills { read, file, gathered: Gathered { report, shards, outcomes, ran } })
            }
            (_, None) => match KillMatrix.run(ran) {
                Ok(Reported { json, summary }) => {
                    let write = Write(report.asked(), Text::new(json.read().to_owned()));
                    let answer = Answer::new(ExitCode::SUCCESS).showing(summary.read());
                    Followed::Reporting(Reporting { write, file: report, answer })
                }
                Err(failure) => Followed::Ended(Ended(Err(failure))),
            },
        }
    }

    fn opened(self, outcomes: Vec<Outcome>) -> Followed {
        let shards = if outcomes.is_empty() { self.shards.into_iter().skip(1).collect() } else { self.shards };
        Gathered { shards, outcomes, ..self }.following()
    }
}

impl State for Kills {
    type Next = Followed;

    fn next(self, read: <Self::Asks as Request>::Answer) -> Followed {
        let Kills { file, gathered, .. } = self;
        let listed = read
            .map_err(|said| Failure::Unreadable { path: file.clone(), said })
            .and_then(|text| Shard::outcomes(file, &text));
        match listed {
            Ok(outcomes) => gathered.opened(outcomes),
            Err(failure) => Followed::Ended(Ended(Err(failure))),
        }
    }
}

impl State for Logging {
    type Next = Followed;

    fn next(self, read: <Self::Asks as Request>::Answer) -> Followed {
        let Logging { files, outcomes, gathered, .. } = self;
        match File::texts::<Vec<Text>>(files, read) {
            Ok(texts) => {
                let Gathered { report, shards: held, ran: before, .. } = gathered;
                let told = outcomes.into_iter().zip(texts).map(|(outcome, text)| outcome.ran(&text));
                let ran = before.into_iter().chain(told).collect();
                let shards = held.into_iter().skip(1).collect();
                Gathered { report, shards, outcomes: Vec::new(), ran }.following()
            }
            Err(failure) => Followed::Ended(Ended(Err(failure))),
        }
    }
}

impl State for Reporting {
    type Next = Ended<Result<Answer, Failure>>;

    fn next(self, written: <Self::Asks as Request>::Answer) -> Ended<Result<Answer, Failure>> {
        let Reporting { file, answer, .. } = self;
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
        Matrix::of(&ran)
    }

    fn measured(&self, matrix: Matrix) -> Report {
        Report::from(matrix)
    }

    fn act(&self, report: Report) -> Result<Reported, Failure> {
        let json = Json::Pretty.written(&report).map_err(Failure::Unserialized)?;
        let summary = Json::Compact.written(&report.summary()).map_err(Failure::Unserialized)?;
        Ok(Reported { json: Shown::said(format_args!("{json}\n")), summary: Shown::said(format_args!("{summary}\n")) })
    }
}
