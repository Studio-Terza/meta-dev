mod log;
mod outcomes;
mod report;

pub(crate) use outcomes::Mutant;

use std::iter;
use std::process::ExitCode;

use console_ports::{Answer, Shown};
use file_ports::Text;
use json_ports::Json;
use machine::{Ended, File, Parse, Request, State, Unparsed, Write, Written};
use machine_derive::{Asking, Next};
use pipeline::Pipeline;

use crate::failure::Failure;
use crate::kills::log::Log;
use crate::kills::outcomes::{Outcome, Outcomes, Ran};
use crate::kills::report::{Matrix, Report};

#[derive(Asking, Debug)]
pub(crate) struct Kills {
    #[asks]
    listed: Parse<Outcomes>,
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
    logs: Vec<Parse<Log>>,
    outcomes: Vec<Outcome>,
    gathered: Gathered,
}

#[derive(Asking, Debug)]
pub(crate) struct Reporting {
    #[asks]
    write: Write,
    answer: Answer,
}

impl Kills {
    pub(crate) fn new(report: File, first: File, rest: impl Iterator<Item = File>) -> Kills {
        let listed = Outcomes::within(&first);
        let shards = iter::once(first).chain(rest).collect();
        Kills { listed, gathered: Gathered { report, shards, outcomes: Vec::new(), ran: Vec::new() } }
    }
}

impl Gathered {
    fn following(self) -> Followed {
        let Gathered { report, shards, outcomes, ran } = self;
        let current = shards.first().cloned();
        match (outcomes.is_empty(), current) {
            (false, Some(directory)) => Followed::Logging(Logging {
                logs: outcomes.iter().map(|outcome| outcome.log(&directory)).collect(),
                outcomes,
                gathered: Gathered { report, shards, outcomes: Vec::new(), ran },
            }),
            (true, Some(directory)) => Followed::Opening(Kills {
                listed: Outcomes::within(&directory),
                gathered: Gathered { report, shards, outcomes, ran },
            }),
            (_, None) => match KillMatrix.run(ran) {
                Ok(Reported { json, summary }) => {
                    let write = Write(report, Text::new(json.read().to_owned()));
                    let answer = Answer::new(ExitCode::SUCCESS).showing(summary.read());
                    Followed::Reporting(Reporting { write, answer })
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
        let failure = match read {
            Ok(Outcomes { outcomes }) => return self.gathered.opened(outcomes),
            Err(Unparsed::Refused { file, said }) => Failure::Unreadable { path: file, said },
            Err(Unparsed::Unread { file, said }) => Failure::Outcomes { path: file, source: said },
        };
        Followed::Ended(Ended(Err(failure)))
    }
}

impl State for Logging {
    type Next = Followed;

    fn next(self, read: <Self::Asks as Request>::Answer) -> Followed {
        let Logging { outcomes, gathered, .. } = self;
        match read.into_iter().collect::<Result<Vec<Log>, _>>().map_err(Failure::from) {
            Ok(logs) => {
                let Gathered { report, shards: held, ran: before, .. } = gathered;
                let told = outcomes.into_iter().zip(logs).map(|(outcome, log)| outcome.ran(log));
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
        let Reporting { write: Write(path, _json), answer } = self;
        Ended(written.map(|Written| answer).map_err(|said| Failure::Unwritable { path, said }))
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
