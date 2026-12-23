use std::collections::BTreeSet;
use std::ops::Not;

use file_ports::{Location, Text};
use graph::Program;
use json_derive::Ours;
use newtype_derive::{Deserialize, Newtype, Serialize};
use workspace::{Spotted, Tree};

use crate::cited::{Behaviour, Named, Placed};

#[derive(Debug, PartialEq, Eq, serde::Deserialize, thiserror::Error)]
#[serde(rename_all = "lowercase")]
pub enum Unsettled {
    #[error("{path}: the audit cites {item}, which no item there is named")]
    Unplaced { path: Location, item: Named },
    #[error("an audit proposal merges into {into}, which no audit abstraction is named")]
    Unnamed { into: Named },
    #[error("an audit proposal into {into} covers \"{behaviour}\", which {into} does not list")]
    Uncovered { into: Named, behaviour: Behaviour },
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Audit {
    #[serde(default)]
    abstraction: Vec<Abstraction>,
    #[serde(default)]
    proposal: Vec<Proposal>,
}

#[derive(Debug, serde::Deserialize, serde::Serialize, Ours)]
#[serde(deny_unknown_fields)]
struct Abstraction {
    name: Named,
    home: Option<Cited>,
    covers: Vec<Behaviour>,
    over: Vec<Domain>,
}

#[derive(Debug, serde::Deserialize, serde::Serialize, Ours)]
#[serde(deny_unknown_fields)]
struct Proposal {
    into: Named,
    covers: Vec<Behaviour>,
    merges: Vec<Cited>,
}

#[derive(Debug, serde::Deserialize, serde::Serialize, Ours)]
#[serde(deny_unknown_fields)]
struct Cited {
    path: Placed,
    item: Named,
}

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq)]
struct Domain(Text);

#[derive(Debug)]
enum Target<'audit> {
    Covered,
    Unnamed,
    Uncovered(&'audit Behaviour),
}

impl Audit {
    #[must_use]
    pub fn unsettled(self, tree: &Tree, program: &Program) -> Vec<Unsettled> {
        let Audit { abstraction, proposal } = self;
        let homes = abstraction.iter().filter_map(|named| named.home.as_ref());
        let merged = proposal.iter().flat_map(|each| each.merges.iter());
        let missing = homes.chain(merged).filter_map(|cited| {
            let Spotted { shown, .. } = cited.path.spotted(tree);
            let unplaced = || Unsettled::Unplaced { path: Location::clone(&shown), item: cited.item.clone() };
            cited.item.placed(program, &shown).is_empty().then(unplaced)
        });
        let unnamed = proposal.iter().filter_map(|each| match each.target(&abstraction) {
            Target::Covered => None,
            Target::Unnamed => Some(Unsettled::Unnamed { into: each.into.clone() }),
            Target::Uncovered(behaviour) => {
                Some(Unsettled::Uncovered { into: each.into.clone(), behaviour: behaviour.clone() })
            }
        });
        missing.chain(unnamed).collect()
    }
}

impl Proposal {
    fn target<'audit>(&'audit self, abstractions: &'audit [Abstraction]) -> Target<'audit> {
        let found = abstractions.iter().find(|abstraction| abstraction.name == self.into);
        let covered: BTreeSet<&Behaviour> = found.map_or_default(|named| named.covers.iter().collect());
        let uncovered = self.covers.iter().find(|behaviour| covered.contains(behaviour).not());
        match (found, uncovered) {
            (None, _) => Target::Unnamed,
            (Some(_named), Some(behaviour)) => Target::Uncovered(behaviour),
            (Some(_named), None) => Target::Covered,
        }
    }
}
