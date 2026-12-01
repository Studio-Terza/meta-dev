use std::collections::BTreeMap;
use std::fmt;
use std::io::{self, Write};
use std::mem;

use pipeline::Measure;
use timer_ports::{Elapsed, Wall};

use crate::told::Told;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Stage {
    Run,
    Find,
    Parse,
    Visit,
    Reduce,
}

#[derive(Debug, Measure)]
pub(crate) struct Spent(BTreeMap<Stage, Elapsed>);

impl Spent {
    pub(crate) fn timed<Made>(&mut self, stage: Stage, work: impl FnOnce() -> Made) -> Made {
        let start = Wall::now();
        let made = work();
        let spent = Spent(BTreeMap::from([(stage, Wall::now().since(start))]));
        *self = mem::take(self).joined(spent);
        made
    }

    pub(crate) fn written(&self, out: &mut impl Write) -> io::Result<Told> {
        writeln!(out, "lint timings in milliseconds, each stage summed over files and threads:")?;
        self.0.iter().try_fold(Told::line(), |told, (stage, elapsed)| {
            writeln!(out, "{elapsed:>7}  {stage}").map(|()| told.joined(Told::line()))
        })
    }
}

impl fmt::Display for Stage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Stage::Run => formatter.write_str("run: wall time of the whole run"),
            Stage::Find => formatter.write_str("find: read the tree once and list its packages and crate roots"),
            Stage::Parse => formatter.write_str("parse: parse each file once"),
            Stage::Visit => {
                formatter.write_str("visit: walk each file's tree once through every lint and the test budget")
            }
            Stage::Reduce => formatter.write_str("reduce: join the graph lints' facts"),
        }
    }
}
