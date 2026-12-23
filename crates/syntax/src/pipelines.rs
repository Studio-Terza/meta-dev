use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use json_derive::Ours;
use newtype_derive::{Deserialize, Newtype, Serialize};
use toml_ports::{Toml, TomlFailure};

use crate::families::{Families, Family, Standing};
use crate::finding::Line;
use crate::smells::Half;

#[derive(Debug, Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gold {
    #[serde(default)]
    family: Vec<Golden>,
}

#[derive(Newtype, Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Pull(u32);

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq)]
struct Commit(String);

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq)]
struct Said(String);

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq)]
struct Held(String);

#[derive(Newtype, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Count(usize);

#[derive(Debug, serde::Deserialize, serde::Serialize, Ours)]
#[serde(deny_unknown_fields)]
struct Golden {
    pull: Pull,
    half: Half,
    before: Commit,
    after: Commit,
    name: Said,
    owner: Vec<Said>,
    members: Vec<Member>,
}

#[derive(Debug, serde::Deserialize, serde::Serialize, Ours)]
#[serde(deny_unknown_fields)]
struct Member {
    path: Held,
    line: Line,
}

#[derive(Debug, serde::Serialize, Ours)]
pub struct Scored<'gold> {
    golden: &'gold Golden,
    covered: Count,
    standing: Standing,
}

#[derive(Debug, serde::Serialize, Ours)]
pub struct Tally {
    families: Count,
    found: Count,
    gone: Count,
}

impl Gold {
    pub fn read(text: &str) -> Result<Gold, TomlFailure> {
        Toml::read(text)
    }

    #[must_use]
    pub fn commits(&self, half: Half) -> BTreeSet<&str> {
        self.family
            .iter()
            .filter(|golden| golden.half == half)
            .flat_map(|golden| [golden.before.0.as_str(), golden.after.0.as_str()])
            .collect()
    }

    #[must_use]
    pub fn scored<'gold>(&'gold self, half: Half, flagged: &BTreeMap<&str, Families>) -> Vec<Scored<'gold>> {
        self.family.iter().filter(|golden| golden.half == half).map(|golden| golden.scored(flagged)).collect()
    }
}

impl Golden {
    fn scored<'gold>(&'gold self, flagged: &BTreeMap<&str, Families>) -> Scored<'gold> {
        let members = self.members.as_slice();
        let before = flagged.get(self.before.0.as_str()).map_or(&[][..], Families::listed);
        let after = flagged.get(self.after.0.as_str()).map_or(&[][..], Families::listed);
        let best = before
            .iter()
            .map(|family| (family.covering(members), family))
            .max_by_key(|(covered, family)| (*covered, Reverse(family.sites().len())));
        let files: BTreeSet<&str> = members.iter().map(|member| member.path.0.as_str()).collect();
        let (covered, standing) =
            best.map_or((0, Standing::Missed), |(covered, family)| (covered, family.standing(covered, after, &files)));
        Scored { golden: self, covered: Count(covered), standing }
    }
}

impl Family {
    fn covering(&self, members: &[Member]) -> usize {
        let held = |member: &&Member| {
            self.sites()
                .iter()
                .filter_map(|site| site.holding(member.path.0.as_str()))
                .any(|span| span.contains(&member.line))
        };
        members.iter().filter(held).count()
    }
}

impl Scored<'_> {
    #[must_use]
    pub fn tally(scored: &[Scored<'_>]) -> Tally {
        Tally {
            families: Count(scored.len()),
            found: Count(scored.iter().filter(|each| !matches!(each.standing, Standing::Missed)).count()),
            gone: Count(scored.iter().filter(|each| matches!(each.standing, Standing::Gone(_))).count()),
        }
    }
}
