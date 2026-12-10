use std::collections::BTreeMap;
use std::io::{self, Write};
use std::mem;
use std::time::Duration;

use pipeline::Measure;
use timer_ports::Wall;

use crate::told::Told;

#[derive(strum::Display, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    #[strum(serialize = "run: wall time of the whole run")]
    Run,
    #[strum(serialize = "find: read the tree once and list its packages and crate roots")]
    Find,
    #[strum(serialize = "parse: parse each file once")]
    Parse,
    #[strum(serialize = "visit: walk each file's tree once through every lint and the test budget")]
    Visit,
    #[strum(serialize = "claim: state each file's claims and facts from what the walk saw")]
    Claim,
    #[strum(serialize = "state: build the items and claims each graph lint states about a file")]
    State,
    #[strum(serialize = "gather: join what every file claimed into one reading")]
    Gather,
    #[strum(serialize = "read: the imports, exports and declarations every name resolves against")]
    Read,
    #[strum(serialize = "resolve: resolve each claim's written path to the item it reaches")]
    Resolve,
    #[strum(serialize = "intern: give every item one identity and index the graph by relation")]
    Intern,
    #[strum(serialize = "afford: read every type's affordances off the graph, once for every judge")]
    Afford,
    #[strum(serialize = "judge: read the claims every graph lint states")]
    Judge,
    #[strum(serialize = "reduce: join the graph lints' facts")]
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
        let lines = self
            .0
            .iter()
            .map(|(stage, spent)| writeln!(out, "{:>10}  {stage}", spent.as_micros()).map(|()| Told::line()))
            .collect::<io::Result<Vec<Told>>>()?;
        Ok(Told::total(lines.into_iter().chain([Told::line()])))
    }
}
