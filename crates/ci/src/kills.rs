mod log;
mod outcomes;
mod report;

use console_ports::{Answer, Argument, Code, Shown};
use file_ports::Location;
use json_ports::Json;
use machine::{Ended, FileOf, State, Step, Write};
use machine_derive::Asking;
use pipeline::Measure;

use crate::failure::Failure;
use crate::kills::log::Log;
use crate::kills::outcomes::{Outcomes, Ran};
use crate::kills::report::{Matrix, Report};

#[derive(Asking, Debug)]
pub(crate) struct Kills {
    #[asks]
    listed: Vec<FileOf<Outcomes>>,
    shards: Vec<Location>,
    report: FileOf<Report>,
}

#[derive(Asking, Debug)]
pub(crate) struct Logging {
    #[asks]
    logs: Vec<FileOf<Log>>,
    outcomes: Outcomes,
    report: FileOf<Report>,
}

#[derive(Asking, Debug)]
pub(crate) struct Reporting {
    #[asks]
    write: Write,
    summary: Shown,
}

impl TryFrom<&[Argument]> for Kills {
    type Error = Failure;

    fn try_from(given: &[Argument]) -> Result<Kills, Failure> {
        let [report, first, rest @ ..] = given else { return Err(Failure::Usage) };
        let shards: Vec<Location> = [first].into_iter().chain(rest).map(Location::from).collect();
        Ok(Kills { listed: shards.iter().map(Outcomes::within).collect(), shards, report: report.into() })
    }
}

impl State for Kills {
    type Next = Step<Logging, Result<Answer, Failure>>;

    fn next(self, read: Self::Answer) -> Self::Next {
        let Kills { shards, report, .. } = self;
        match read.into_iter().collect::<Result<Vec<Outcomes>, _>>() {
            Ok(listed) => {
                let placed = shards.iter().zip(listed).map(|(shard, outcomes)| outcomes.under(shard));
                let outcomes: Outcomes = placed.collect();
                Step::Next(Logging { logs: outcomes.logs(), outcomes, report })
            }
            Err(unparsed) => Step::Ended(Ended::new(Err(Failure::from(unparsed)))),
        }
    }
}

impl State for Logging {
    type Next = Step<Reporting, Result<Answer, Failure>>;

    fn next(self, read: Self::Answer) -> Self::Next {
        let Logging { outcomes, report, .. } = self;
        let logged = read.into_iter().collect::<Result<Vec<Log>, _>>().map_err(Failure::from);
        match logged.and_then(|logs| Reporting::of(outcomes.ran(logs), &report)) {
            Ok(reporting) => Step::Next(reporting),
            Err(failure) => Step::Ended(Ended::new(Err(failure))),
        }
    }
}

impl Reporting {
    fn of(ran: Vec<Ran>, file: &FileOf<Report>) -> Result<Reporting, Failure> {
        let report = Report::from(Matrix::total(ran.into_iter().map(Ran::matrix)));
        let summary = Json::Compact.written(&report.summary()).map_err(Failure::Unserialized)?;
        Ok(Reporting { write: file.write(&report)?, summary: Shown::said(format_args!("{summary}\n")) })
    }
}

impl State for Reporting {
    type Next = Ended<Result<Answer, Failure>>;

    fn next(self, wrote: Self::Answer) -> Self::Next {
        let Reporting { write, summary } = self;
        Ended::new(match wrote {
            Ok(_written) => Ok(Answer::new(Code::Passed).showing(summary)),
            Err(said) => Err(Failure::Unwritten(write, said)),
        })
    }
}
