use std::num::NonZeroU32;

use file_ports::Location;
use json_derive::Ours;
use newtype_derive::{Deserialize, Newtype, Serialize};

use crate::cited::{Named, Placed};
use crate::finding::Findings;
use crate::placed::Spans;
use crate::tree::Tree;

#[derive(Debug, Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Smells {
    #[serde(default)]
    smell: Vec<Smell>,
}

#[derive(Debug, serde::Deserialize, serde::Serialize, Ours)]
#[serde(deny_unknown_fields)]
struct Smell {
    owner: Said,
    words: Said,
    path: Placed,
    item: Option<Named>,
    fixed: Option<Pull>,
}

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq)]
struct Said(String);

impl Said {
    fn read(&self) -> &str {
        &self.0
    }
}

#[derive(Newtype, Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Pull(NonZeroU32);

#[derive(Newtype, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Headline(&'static str);

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, strum::Display, serde::Serialize, serde::Deserialize, Ours,
)]
#[strum(serialize_all = "lowercase")]
#[serde(rename_all = "lowercase")]
pub enum Half {
    Tune,
    Test,
}

#[derive(Debug, serde::Serialize, Ours)]
#[serde(rename_all = "kebab-case")]
enum Standing {
    Fixed(Pull),
    Gone,
    Unplaced,
    Flagged(Vec<Headline>),
}

#[derive(Debug, serde::Serialize, Ours)]
pub(crate) struct Smelled {
    half: Half,
    smell: Smell,
    shown: Placed,
    standing: Standing,
}

impl Smells {
    pub(crate) fn judged(self, half: Half, tree: &Tree, findings: &Findings) -> Vec<Smelled> {
        let judged = |smell: Smell| {
            let real = smell.path.real(tree);
            let shown = tree.shown(&real);
            let placed = smell.item.as_ref().map(|named| named.placed(tree, &real));
            let standing = match (smell.fixed, tree.below(&real).next(), placed) {
                (Some(pull), _, _) => Standing::Fixed(pull),
                (None, None, _) => Standing::Gone,
                (None, Some(_present), Some(items)) if items.lines().is_empty() => Standing::Unplaced,
                (None, Some(_present), items) => {
                    let flagging = findings.flagging(&shown, items.as_ref().map(Spans::lines));
                    Standing::Flagged(flagging.into_iter().map(Headline).collect())
                }
            };
            Smelled { half, smell, shown: Placed::new(Location::clone(&shown)), standing }
        };
        self.smell.into_iter().filter(|smell| Half::of(smell.owner.read()) == half).map(judged).collect()
    }
}

impl Half {
    const TUNED_FIRST_DIGITS: u32 = 11;
    const HEX: u32 = 16;

    fn of(owner: &str) -> Half {
        let first = owner.chars().next().and_then(|digit| digit.to_digit(Half::HEX));
        match first {
            Some(digit) if digit < Half::TUNED_FIRST_DIGITS => Half::Tune,
            Some(_) | None => Half::Test,
        }
    }
}
