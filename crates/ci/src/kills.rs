mod log;
mod outcomes;
mod report;

pub(crate) use log::{Binary, BinaryName, Package};
pub(crate) use outcomes::Mutant;
pub(crate) use report::Reach;

use std::process::ExitCode;

use console_ports::{Answer, Shown};
use file_ports::Text;
use json_ports::Json;
use machine::{Answerer, Driven, Ended, Played, Read, Refusal, Tape, Write, Written};
use machine_derive::{Next, State};
use pipeline::Pipeline;

use crate::failure::Failure;
use crate::kills::outcomes::{Outcome, Ran, Shard};
use crate::kills::report::{Matrix, Report};
use crate::named::File;

#[derive(Clone, Debug)]
pub struct Kills {
    report: File,
    shards: Vec<File>,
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
    kills: Kills,
    outcomes: Vec<Outcome>,
    ran: Vec<Ran>,
}

#[derive(Next, Debug)]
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
    file: File,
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

impl Kills {
    pub(crate) fn new(report: File, shards: Vec<File>) -> Kills {
        Kills { report, shards }
    }

    pub(crate) fn played<A: Answerer>(self, tape: Tape<A>) -> Played<Result<Answer, Failure>> {
        Gathered { kills: self, outcomes: Vec::new(), ran: Vec::new() }.following().driven(tape)
    }
}

impl Gathered {
    fn following(self) -> Followed {
        let Gathered { kills, outcomes, ran } = self;
        let current = kills.shards.first().cloned();
        match (outcomes.is_empty(), current) {
            (false, Some(directory)) => {
                let files: Vec<File> = outcomes.iter().map(|outcome| outcome.log(&directory)).collect();
                Followed::Logging(Logging {
                    reads: File::reads(&files),
                    files,
                    outcomes,
                    gathered: Gathered { kills, outcomes: Vec::new(), ran },
                })
            }
            (true, Some(directory)) => {
                let file = Shard::listing(&directory);
                let read = Read(file.asked());
                Followed::Opening(Opening { read, file, gathered: Gathered { kills, outcomes, ran } })
            }
            (_, None) => match KillMatrix.run(ran) {
                Ok(Reported { json, summary }) => {
                    let write = Write(kills.report.asked(), Text::new(json.read().to_owned()));
                    let answer = Answer::new(ExitCode::SUCCESS).showing(summary.read());
                    Followed::Reporting(Reporting { write, file: kills.report, answer })
                }
                Err(failure) => Followed::Ended(Ended(Err(failure))),
            },
        }
    }

    fn opened(self, outcomes: Vec<Outcome>) -> Followed {
        let Gathered { kills, ran, .. } = self;
        let shards = if outcomes.is_empty() { kills.shards.into_iter().skip(1).collect() } else { kills.shards };
        Gathered { kills: Kills { shards, ..kills }, outcomes, ran }.following()
    }

    fn opening(state: Opening, read: Result<Text, Refusal>) -> Followed {
        let Opening { file, gathered, .. } = state;
        let listed = read
            .map_err(|said| Failure::Unreadable { path: file.clone(), said })
            .and_then(|text| Shard::outcomes(file, &text));
        match listed {
            Ok(outcomes) => gathered.opened(outcomes),
            Err(failure) => Followed::Ended(Ended(Err(failure))),
        }
    }

    fn logging(state: Logging, read: Vec<Result<Text, Refusal>>) -> Followed {
        let Logging { files, outcomes, gathered, .. } = state;
        match File::texts::<Vec<Text>>(files, read) {
            Ok(texts) => {
                let Gathered { kills, ran, .. } = gathered;
                let told = outcomes.into_iter().zip(texts).map(|(outcome, text)| outcome.ran(&text));
                let logged = ran.into_iter().chain(told).collect();
                let shards = kills.shards.into_iter().skip(1).collect();
                Gathered { kills: Kills { shards, ..kills }, outcomes: Vec::new(), ran: logged }.following()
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
