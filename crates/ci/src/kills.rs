mod log;
mod outcomes;
mod report;

pub(crate) use outcomes::Mutant;

use std::process::ExitCode;

use console_ports::{Answer, Argument, Shown};
use json_ports::Json;
use machine::{Ended, File, FileOf, Request, State, Unparsed};
use machine_derive::{Asking, Next};
use pipeline::Pipeline;

use crate::failure::Failure;
use crate::kills::log::Log;
use crate::kills::outcomes::{Outcomes, Ran};
use crate::kills::report::{Matrix, Report};
use crate::writing::Writing;

#[derive(Asking, Debug)]
pub(crate) struct Kills {
    #[asks]
    listed: FileOf<Outcomes>,
    directory: File,
    gathered: Gathered,
}

#[derive(Debug)]
struct KillMatrix;

#[derive(Debug)]
struct Reported {
    report: Report,
    summary: Shown,
}

#[derive(Debug)]
struct Gathered {
    report: FileOf<Report>,
    shards: Vec<File>,
    ran: Vec<Ran>,
}

#[derive(Next, Debug)]
pub(crate) enum Followed {
    Opening(Kills),
    Logging(Logging),
    Reporting(Writing),
    Ended(Ended<Result<Answer, Failure>>),
}

#[derive(Asking, Debug)]
pub(crate) struct Logging {
    #[asks]
    logs: Vec<FileOf<Log>>,
    outcomes: Outcomes,
    gathered: Gathered,
}

impl TryFrom<&[Argument]> for Kills {
    type Error = Failure;

    fn try_from(given: &[Argument]) -> Result<Kills, Failure> {
        let [report, first, rest @ ..] = given else { return Err(Failure::Usage) };
        let gathered =
            Gathered { report: report.into(), shards: rest.iter().map(File::from).collect(), ran: Vec::new() };
        Ok(Kills::opening(first.into(), gathered))
    }
}

impl Kills {
    fn opening(directory: File, gathered: Gathered) -> Kills {
        Kills { listed: Outcomes::within(&directory), directory, gathered }
    }
}

impl Gathered {
    fn following(self) -> Followed {
        match self.shards.split_first() {
            Some((directory, left)) => {
                Followed::Opening(Kills::opening(directory.clone(), Gathered { shards: left.to_vec(), ..self }))
            }
            None => self.reported(),
        }
    }

    fn reported(self) -> Followed {
        let Gathered { report, ran, .. } = self;
        let writing = KillMatrix.run(ran).and_then(|Reported { report: held, summary }| {
            let answer = Answer::new(ExitCode::SUCCESS).showing(summary.read());
            Ok(Writing::answering(answer).writing(report.write(&held)?))
        });
        match writing {
            Ok(reporting) => Followed::Reporting(reporting),
            Err(failure) => Followed::Ended(Ended::new(Err(failure))),
        }
    }
}

impl State for Kills {
    type Next = Followed;

    fn next(self, read: <Self::Asks as Request>::Answer) -> Followed {
        let Kills { directory, gathered, .. } = self;
        let failure = match read {
            Ok(outcomes) => {
                return Followed::Logging(Logging { logs: outcomes.logs(&directory), outcomes, gathered });
            }
            Err(Unparsed::Refused { file, said }) => Failure::Unreadable { path: file, said },
            Err(Unparsed::Unread { file, said }) => Failure::Outcomes { path: file, source: said },
        };
        Followed::Ended(Ended::new(Err(failure)))
    }
}

impl State for Logging {
    type Next = Followed;

    fn next(self, read: <Self::Asks as Request>::Answer) -> Followed {
        let Logging { outcomes, gathered, .. } = self;
        match read.into_iter().collect::<Result<Vec<Log>, _>>().map_err(Failure::from) {
            Ok(logs) => {
                let ran = gathered.ran.into_iter().chain(outcomes.ran(logs)).collect();
                Gathered { ran, ..gathered }.following()
            }
            Err(failure) => Followed::Ended(Ended::new(Err(failure))),
        }
    }
}

impl Pipeline for KillMatrix {
    type Unit = Ran;
    type Parsed = Matrix;
    type Measured = Report;
    type Act = Result<Reported, Failure>;

    fn parsed(&self, ran: Ran) -> Matrix {
        ran.matrix()
    }

    fn measured(&self, matrix: Matrix) -> Report {
        Report::from(matrix)
    }

    fn act(&self, report: Report) -> Result<Reported, Failure> {
        let summary = Json::Compact.written(&report.summary()).map_err(Failure::Unserialized)?;
        Ok(Reported { report, summary: Shown::said(format_args!("{summary}\n")) })
    }
}
