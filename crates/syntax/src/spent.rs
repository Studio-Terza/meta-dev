use std::collections::BTreeMap;
use std::io::{self, Write};
use std::mem;
use std::time::Duration;

use json_derive::Ours;
use json_ports::Json;
use newtype::Newtype;
use newtype_derive::{Newtype, Serialize};
use pipeline::Measure;
use timer_ports::Wall;
use variant_ports::Meaning;

use crate::told::Told;

#[derive(
    strum::IntoStaticStr,
    strum::EnumMessage,
    Ours,
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    serde::Serialize,
    serde::Deserialize,
)]
#[strum(serialize_all = "kebab-case")]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Stage {
    #[strum(message = "the wall time of the whole run")]
    Run,
    #[strum(message = "read the tree once and list its packages and crate roots")]
    Find,
    #[strum(message = "parse each file once")]
    Parse,
    #[strum(message = "walk each file's tree once through every lint and the test budget")]
    Visit,
    #[strum(message = "state each file's facts from what the walk saw")]
    Claim,
    #[strum(message = "join what every file claimed into one reading")]
    Gather,
    #[strum(message = "judge the lints' joined facts")]
    Reduce,
}

#[derive(Newtype, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Micros(u128);

#[derive(Newtype, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Said(String);

#[derive(Debug, serde::Serialize, Ours)]
pub(crate) struct Timing {
    stage: Stage,
    micros: Micros,
    said: Said,
}

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct Spent(BTreeMap<Stage, Duration>);
}

impl Timing {
    fn of(stage: Stage, spent: Duration) -> Timing {
        let said = Said::new(stage.meaning().to_owned());
        Timing { stage, micros: Micros::new(spent.as_micros()), said }
    }
}

impl Spent {
    pub(crate) fn timed<Made>(&mut self, stage: Stage, work: impl FnOnce() -> Made) -> Made {
        let start = Wall::now();
        let made = work();
        let spent = Spent(BTreeMap::from([(stage, Duration::from(Wall::now().since(start)))]));
        *self = mem::take(self).joined(spent);
        made
    }

    pub(crate) fn written(&self, out: &mut impl Write) -> io::Result<Told> {
        let timings = self.0.iter().map(|(stage, spent)| Timing::of(*stage, *spent));
        let lines = timings
            .map(|timing| {
                let shown = Json::Compact.written(&timing).map_err(io::Error::other)?;
                writeln!(out, "{shown}").map(|()| Told::line())
            })
            .collect::<io::Result<Vec<Told>>>()?;
        Ok(Told::total(lines))
    }
}
