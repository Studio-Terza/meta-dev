use file_ports::{Location, Text};
use graph::Program;
use json_derive::Ours;
use lints::{Findings, Rule};
use number_ports::Ordinal;
use workspace::{Spotted, Tree};

use crate::cited::{Named, Placed};

#[derive(Debug, Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Smells {
    #[serde(default)]
    smell: Vec<Smell>,
}

#[derive(Debug, serde::Deserialize, serde::Serialize, Ours)]
#[serde(deny_unknown_fields)]
struct Smell {
    owner: Text,
    words: Text,
    path: Placed,
    item: Option<Named>,
    fixed: Option<Ordinal>,
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, strum::Display, serde::Serialize, serde::Deserialize, Ours,
)]
#[strum(serialize_all = "lowercase")]
#[serde(rename_all = "lowercase")]
pub enum Half {
    Tune,
    Test,
}

#[derive(strum::Display, Clone, Copy, Debug)]
enum Sealed {
    #[strum(to_string = "b")]
    From,
}

#[derive(Debug, serde::Serialize, Ours)]
#[serde(rename_all = "kebab-case")]
enum Standing {
    Fixed(Ordinal),
    Gone,
    Unplaced,
    Flagged(Vec<Rule>),
}

#[derive(Debug, serde::Serialize, Ours)]
pub struct Smelled {
    half: Half,
    smell: Smell,
    shown: Placed,
    standing: Standing,
}

impl Smells {
    #[must_use]
    pub fn judged(self, half: Half, tree: &Tree, program: &Program, findings: &Findings) -> Vec<Smelled> {
        let judged = |smell: Smell| {
            let Spotted { real, shown } = smell.path.spotted(tree);
            let placed = smell.item.as_ref().map(|named| named.placed(program, &shown));
            let standing = match (smell.fixed, tree.below(&real).next(), placed) {
                (Some(pull), _, _) => Standing::Fixed(pull),
                (None, None, _) => Standing::Gone,
                (None, Some(_present), Some(items)) if items.is_empty() => Standing::Unplaced,
                (None, Some(_present), items) => {
                    let flagging = findings.flagging(&shown, items.as_deref());
                    Standing::Flagged(flagging.into_iter().collect())
                }
            };
            Smelled { half, smell, shown: Placed::new(Location::clone(&shown)), standing }
        };
        self.smell.into_iter().filter(|smell| Half::from(&smell.owner) == half).map(judged).collect()
    }
}

impl From<&Text> for Half {
    fn from(owner: &Text) -> Half {
        if *owner < Text::told(&Sealed::From) { Half::Tune } else { Half::Test }
    }
}
