use std::collections::BTreeMap;
use std::mem;

use file_ports::Text;
use json_derive::Ours;
use number_ports::Count;
use pipeline::Measure;
use timer_ports::{Elapsed, Unit, Wall};
use variant_ports::Meaning;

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
    #[strum(message = "state each file's claims and facts from what the walk saw")]
    Claim,
    #[strum(message = "build the items and claims each graph lint states about a file")]
    State,
    #[strum(message = "join what every file claimed into one reading")]
    Gather,
    #[strum(message = "the imports, exports and declarations every name resolves against")]
    Read,
    #[strum(message = "resolve each claim's written path to the item it reaches")]
    Resolve,
    #[strum(message = "give every item one identity and index the graph by relation")]
    Intern,
    #[strum(message = "read every type's affordances off the graph, once for every judge")]
    Afford,
    #[strum(message = "resolve what each body names, beside the graph")]
    Speak,
    #[strum(message = "read the claims every graph lint states")]
    Judge,
    #[strum(message = "join the graph lints' facts")]
    Reduce,
}

#[derive(Debug, serde::Serialize, Ours)]
pub(crate) struct Timing {
    stage: Stage,
    micros: Count,
    said: Text,
}

#[derive(newtype_derive::Measure, Debug, Default)]
pub(crate) struct Spent(BTreeMap<Stage, Elapsed>);

impl Spent {
    pub(crate) fn timed<Made>(&mut self, stage: Stage, work: impl FnOnce() -> Made) -> Made {
        let start = Wall::now();
        let made = work();
        let spent = Spent(BTreeMap::from([(stage, Wall::now().since(start))]));
        *self = mem::take(self).joined(spent);
        made
    }

    pub(crate) fn timings(&self) -> impl Iterator<Item = Timing> {
        self.0.iter().map(|(stage, spent)| Timing {
            stage: *stage,
            micros: spent.whole(Unit::Micros),
            said: Text::told(&stage.meaning()),
        })
    }
}
