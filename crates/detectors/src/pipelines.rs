use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use claims::Line;
use file_ports::{Location, Text};
use json_derive::Ours;
use newtype_derive::{Deserialize, Newtype, Serialize};
use number_ports::{Count, Ordinal};
use toml_ports::{Toml, Unread};

use crate::families::{Families, Family, Standing};
use crate::smells::Half;

#[derive(Debug, Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gold {
    #[serde(default)]
    family: Vec<Golden>,
}

#[derive(Newtype, Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Pull(Ordinal);

#[derive(Debug, serde::Deserialize, serde::Serialize, Ours)]
#[serde(deny_unknown_fields)]
struct Golden {
    pull: Pull,
    half: Half,
    before: Text,
    after: Text,
    name: Text,
    owner: Vec<Text>,
    members: Vec<Member>,
}

#[derive(Debug, serde::Deserialize, serde::Serialize, Ours)]
#[serde(deny_unknown_fields)]
struct Member {
    path: Location,
    line: Line,
}

#[derive(Debug, serde::Serialize, Ours)]
pub struct Scored<'gold> {
    golden: &'gold Golden,
    covered: Count,
    standing: Standing,
}

#[derive(Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize, Ours)]
pub struct Tally {
    families: Count,
    found: Count,
    gone: Count,
}

impl Gold {
    pub fn read(text: &Text) -> Result<Gold, Unread> {
        Toml::read(text)
    }

    #[must_use]
    pub fn commits(&self, half: Half) -> BTreeSet<&Text> {
        self.family
            .iter()
            .filter(|golden| golden.half == half)
            .flat_map(|golden| [&golden.before, &golden.after])
            .collect()
    }

    #[must_use]
    pub fn scored<'gold>(&'gold self, half: Half, flagged: &BTreeMap<&Text, Families>) -> Vec<Scored<'gold>> {
        self.family.iter().filter(|golden| golden.half == half).map(|golden| golden.scored(flagged)).collect()
    }
}

impl Golden {
    fn scored<'gold>(&'gold self, flagged: &BTreeMap<&Text, Families>) -> Scored<'gold> {
        let members = self.members.as_slice();
        let before = flagged.get(&self.before).map_or(&[][..], Families::listed);
        let after = flagged.get(&self.after).map_or(&[][..], Families::listed);
        let best = before
            .iter()
            .map(|family| (family.covering(members), family))
            .max_by_key(|(covered, family)| (*covered, Reverse(family.sites().len())));
        let files: BTreeSet<&Location> = members.iter().map(|member| &member.path).collect();
        let (covered, standing) = best.map_or_else(
            || (Count::default(), Standing::Missed),
            |(covered, family)| (covered, family.standing(covered, after, &files)),
        );
        Scored { golden: self, covered, standing }
    }
}

impl Family {
    fn covering(&self, members: &[Member]) -> Count {
        let held = |member: &&Member| {
            self.sites().iter().filter_map(|site| site.holding(&member.path)).any(|span| span.contains(&member.line))
        };
        Count::of(members.iter().filter(held))
    }
}

impl Scored<'_> {
    #[must_use]
    pub fn tally(scored: &[Scored<'_>]) -> Tally {
        Tally {
            families: Count::of(scored),
            found: Count::of(scored.iter().filter(|each| !matches!(each.standing, Standing::Missed))),
            gone: Count::of(scored.iter().filter(|each| matches!(each.standing, Standing::Gone(_)))),
        }
    }
}
