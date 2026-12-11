use std::collections::{BTreeMap, BTreeSet};

use newtype::{Deserialize, Newtype, Ours, Serialize};
use toml_ports::Toml;

use crate::families::{Families, Family, Shape};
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

#[derive(Newtype, Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Row(usize);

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
    line: Row,
}

#[derive(Debug, serde::Serialize, Ours)]
#[serde(rename_all = "lowercase")]
enum Standing {
    Missed,
    Kept(Shape),
    Gone(Shape),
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

impl Commit {
    fn read(&self) -> &str {
        &self.0
    }
}

impl Held {
    fn read(&self) -> &str {
        &self.0
    }
}

impl Row {
    fn number(self) -> usize {
        self.0
    }
}

impl Gold {
    pub fn read(text: &str) -> Result<Gold, toml_ports::TomlFailure> {
        Toml::read(text)
    }

    #[must_use]
    pub fn commits(&self, half: Half) -> BTreeSet<&str> {
        self.family
            .iter()
            .filter(|golden| golden.half == half)
            .flat_map(|golden| [golden.before.read(), golden.after.read()])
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
        let before = flagged.get(self.before.read()).map_or(&[][..], Families::listed);
        let after = flagged.get(self.after.read()).map_or(&[][..], Families::listed);
        let best = before
            .iter()
            .map(|family| (family.covering(members), family))
            .max_by_key(|(covered, family)| (*covered, std::cmp::Reverse(family.sites().len())));
        let covered = best.as_ref().map_or(0, |(covered, _family)| *covered);
        let files: BTreeSet<&str> = members.iter().map(|member| member.path.read()).collect();
        let found = best.map(|(_covered, family)| family.key()).filter(|_shape| covered >= Family::LEAST);
        let standing = match found {
            Some(shape) if after.iter().any(|later| later.key() == shape && later.within(&files) >= Family::LEAST) => {
                Standing::Kept(shape.clone())
            }
            Some(shape) => Standing::Gone(shape.clone()),
            None => Standing::Missed,
        };
        Scored { golden: self, covered: Count(covered), standing }
    }
}

impl Family {
    fn covering(&self, members: &[Member]) -> usize {
        let held = |member: &&Member| {
            self.sites()
                .iter()
                .filter_map(|site| site.holding(member.path.read()))
                .any(|span| span.contains(&member.line.number()))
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
