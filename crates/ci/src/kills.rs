mod log;
mod outcomes;
mod report;

pub(crate) use report::Reach;

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

use console_ports::Answer;
use json_ports::Json;
use machine::{Driven, Ended, Next, Played, Read, Refusal, State, Tape, Write, Written};
use pipeline::Pipeline;

use crate::failure::Failure;
use crate::kills::outcomes::{Outcome, Ran, Shard};
use crate::kills::report::{Matrix, Report};

#[derive(Clone, Debug)]
pub struct Kills {
    report: PathBuf,
    shards: Vec<PathBuf>,
}

#[derive(Debug)]
struct KillMatrix;

#[derive(Debug)]
struct Reported {
    json: String,
    summary: String,
}

#[derive(Debug)]
struct Gathered {
    kills: Kills,
    shard: usize,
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
#[state(to = Followed, by = Opening::opened)]
struct Opening {
    #[asks]
    read: Read,
    gathered: Gathered,
}

#[derive(State, Debug)]
#[state(to = Followed, by = Logging::logged)]
struct Logging {
    #[asks]
    read: Read,
    outcome: Outcome,
    gathered: Gathered,
}

#[derive(State, Debug)]
#[state(to = Ended<Result<Answer, Failure>>, by = Reporting::written)]
struct Reporting {
    #[asks]
    write: Write,
    summary: String,
}

impl Kills {
    pub(crate) fn new(report: &OsString, shards: &[OsString]) -> Kills {
        Kills { report: PathBuf::from(report), shards: shards.iter().map(PathBuf::from).collect() }
    }

    pub(crate) fn played(self, tape: Tape<'_>) -> Played<Result<Answer, Failure>> {
        Gathered { kills: self, shard: 0, outcomes: Vec::new(), ran: Vec::new() }.following().driven(tape)
    }
}

impl Gathered {
    fn following(self) -> Followed {
        let Gathered { kills, shard, outcomes, ran } = self;
        let current = kills.shards.get(shard).cloned();
        match (outcomes.split_first(), current) {
            (Some((outcome, rest)), Some(directory)) => Followed::Logging(Logging {
                read: Read(outcome.log(&directory)),
                outcome: outcome.clone(),
                gathered: Gathered { kills, shard, outcomes: rest.to_vec(), ran },
            }),
            (None, Some(directory)) => {
                let read = Read(Shard::listing(&directory));
                Followed::Opening(Opening { read, gathered: Gathered { kills, shard, outcomes, ran } })
            }
            (_, None) => match KillMatrix.run(ran) {
                Ok(Reported { json, summary }) => {
                    Followed::Reporting(Reporting { write: Write(kills.report, json), summary })
                }
                Err(failure) => Followed::Ended(Ended(Err(failure))),
            },
        }
    }

    fn opened(self, outcomes: Vec<Outcome>) -> Followed {
        let shard = if outcomes.is_empty() { self.shard + 1 } else { self.shard };
        Gathered { shard, outcomes, ..self }.following()
    }
}

impl Opening {
    fn opened(self, read: Result<String, Refusal>) -> Followed {
        let Opening { read: asked, gathered } = self;
        let listed = read
            .map_err(|said| Failure::Unreadable { path: asked.0.clone(), said })
            .and_then(|text| Shard::outcomes(asked.0, &text));
        match listed {
            Ok(outcomes) => gathered.opened(outcomes),
            Err(failure) => Followed::Ended(Ended(Err(failure))),
        }
    }
}

impl Logging {
    fn logged(self, read: Result<String, Refusal>) -> Followed {
        let Logging { read: asked, outcome, gathered } = self;
        match read {
            Ok(text) => {
                let Gathered { kills, shard, outcomes, ran } = gathered;
                let logged = ran.into_iter().chain([outcome.ran(&text)]).collect();
                Gathered { kills, shard, outcomes: Vec::new(), ran: logged }.opened(outcomes)
            }
            Err(said) => Followed::Ended(Ended(Err(Failure::Unreadable { path: asked.0, said }))),
        }
    }
}

impl Reporting {
    fn written(self, written: Result<Written, Refusal>) -> Ended<Result<Answer, Failure>> {
        let Reporting { write, summary } = self;
        let answered = written.map(|Written| Answer::new(ExitCode::SUCCESS).showing(summary));
        Ended(answered.map_err(|said| Failure::Unwritable { path: write.0, said }))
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
        Ok(Reported { json: [json.as_str(), "\n"].concat(), summary: format!("{report}\n") })
    }
}
