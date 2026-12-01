use std::collections::BTreeMap;
use std::fmt;
use std::io::{self, Write};
use std::mem;
use std::time::Duration;

use pipeline::Measure;
use timer_ports::Wall;

use crate::told::Told;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    Run,
    Find,
    Parse,
    Visit,
    Reduce,
}

pipeline::measured! {
    #[derive(Debug)]
    pub struct Spent(BTreeMap<Stage, Duration>);
}

impl Spent {
    pub fn timed<Made>(&mut self, stage: Stage, work: impl FnOnce() -> Made) -> Made {
        let start = Wall::now();
        let made = work();
        let spent = Spent(BTreeMap::from([(stage, Duration::from(Wall::now().since(start)))]));
        *self = mem::take(self).joined(spent);
        made
    }

    pub(crate) fn written(&self, out: &mut impl Write) -> io::Result<Told> {
        writeln!(out, "lint timings in microseconds, each stage summed over files and threads:")?;
        self.0.iter().try_fold(Told::line(), |told, (stage, spent)| {
            writeln!(out, "{:>10}  {stage}", spent.as_micros()).map(|()| told.joined(Told::line()))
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
