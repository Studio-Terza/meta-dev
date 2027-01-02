mod log;
mod outcomes;
mod report;

use std::future::{Ready, ready};

use console_ports::{Argument, Shown};
use file_ports::Location;
use json_ports::Json;
use machine::{FileOf, State, Write};
use machine_derive::Asking;

use crate::failure::Failure;
use crate::kills::log::Log;
use crate::kills::outcomes::{Outcomes, Ran};
use crate::kills::report::{Report, Run, Summary};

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
    summary: Summary,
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
    type Failure = Failure;
    type Next = Logging;

    fn next(self, listed: Self::Answer) -> Result<Logging, Failure> {
        let Kills { shards, report, .. } = self;
        let outcomes: Outcomes = shards.iter().zip(listed).map(|(shard, outcomes)| outcomes.under(shard)).collect();
        Ok(Logging { logs: outcomes.logs(), outcomes, report })
    }
}

impl State for Logging {
    type Failure = Failure;
    type Next = Reporting;

    fn next(self, logs: Self::Answer) -> Result<Reporting, Failure> {
        let Logging { outcomes, report: file, .. } = self;
        let report = Report::from(outcomes.ran(logs).into_iter().map(Ran::run).collect::<Vec<Run>>());
        Ok(Reporting { write: file.write(&report)?, summary: report.summary() })
    }
}

impl State for Reporting {
    type Failure = Failure;
    type Next = Ready<Shown>;

    fn next(self, _written: Self::Answer) -> Result<Ready<Shown>, Failure> {
        Ok(ready(Shown::said(format_args!("{}\n", Json::Compact.written(&self.summary)?))))
    }
}
