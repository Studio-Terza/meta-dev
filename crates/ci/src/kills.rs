mod log;
mod outcomes;
mod report;

pub(crate) use log::{Binary, BinaryName, Package};
pub(crate) use outcomes::Mutant;
pub(crate) use report::Reach;

use std::process::ExitCode;

use console_ports::{Answer, Shown};
use dispatch_ports::Shell;
use file_ports::{Bytes, Files};
use json_ports::Json;
use newtype::Wrapping;
use pipeline::Pipeline;
use timer_ports::Clock;

use crate::failure::Failure;
use crate::kills::outcomes::{Ran, Shard};
use crate::kills::report::{Matrix, Report};
use crate::named::File;
use crate::ports::Ports;

#[derive(Debug)]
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

impl Kills {
    pub(crate) fn new(report: File, shards: Vec<File>) -> Kills {
        Kills { report, shards }
    }

    pub(crate) fn answered(&self, ports: &Ports<'_, impl Files, impl Clock, impl Shell>) -> Result<Answer, Failure> {
        let read = self.shards.iter().map(|shard| Shard::read(shard, |path| ports.read(path)));
        let shards = read.collect::<Result<Vec<Vec<Ran>>, Failure>>()?;
        let reported = KillMatrix.run(shards.into_iter().flatten())?;
        ports.filed(&self.report, |files, path| files.write(path.inner(), Bytes::from(reported.json.as_ref())))?;
        Ok(Answer::new(ExitCode::SUCCESS).showing(reported.summary))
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
        Ok(Reported { json: Shown::said(format_args!("{json}\n")), summary: Shown::said(format_args!("{report}\n")) })
    }
}
