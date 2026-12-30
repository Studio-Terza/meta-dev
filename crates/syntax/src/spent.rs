use std::collections::BTreeMap;
use std::io::{self, Write};
use std::mem;

use json_derive::Ours;
use json_ports::Json;
use newtype::Newtype;
use newtype_derive::{Newtype, Serialize};
use pipeline::Measure;
use timer_ports::{Elapsed, Wall};

use crate::lines::Lines;

#[derive(
    strum::Display, Ours, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Stage {
    #[strum(to_string = "the wall time of the whole run")]
    Run,
    #[strum(to_string = "read the tree once and list its packages and crate roots")]
    Find,
    #[strum(to_string = "parse each file once")]
    Parse,
    #[strum(to_string = "walk each file's tree once through every lint and the test budget")]
    Visit,
    #[strum(to_string = "state each file's facts from what the walk saw")]
    Claim,
    #[strum(to_string = "join what every file claimed into one reading")]
    Gather,
    #[strum(to_string = "judge the lints' joined facts")]
    Reduce,
}

#[derive(Newtype, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Said(String);

#[derive(Debug, serde::Serialize, Ours)]
pub(crate) struct Timing {
    stage: Stage,
    micros: Elapsed,
    said: Said,
}

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct Spent(BTreeMap<Stage, Elapsed>);
}

impl Timing {
    fn of(stage: Stage, micros: Elapsed) -> Timing {
        Timing { stage, micros, said: Said::new(stage.to_string()) }
    }
}

impl Spent {
    pub(crate) fn timed<Made>(&mut self, stage: Stage, work: impl FnOnce() -> Made) -> Made {
        let start = Wall::now();
        let made = work();
        let spent = Spent(BTreeMap::from([(stage, Wall::now().since(start))]));
        *self = mem::take(self).joined(spent);
        made
    }

    pub(crate) fn written(&self, out: &mut impl Write) -> io::Result<Lines> {
        let timings = self.0.iter().map(|(stage, spent)| Timing::of(*stage, *spent));
        let lines = timings
            .map(|timing| {
                let shown = Json::Compact.written(&timing).map_err(io::Error::other)?;
                writeln!(out, "{shown}").map(|()| Lines::ONE)
            })
            .collect::<io::Result<Vec<Lines>>>()?;
        Ok(Lines::total(lines))
    }
}
