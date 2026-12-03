use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use toml_ports::Toml;

use crate::lints::Family;
use crate::smells::Half;

#[derive(Debug, Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gold {
    #[serde(default)]
    family: Vec<Golden>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Golden {
    pull: u32,
    half: Half,
    before: String,
    after: String,
    name: String,
    owner: Vec<String>,
    members: Vec<Member>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Member {
    path: String,
    line: usize,
}

#[derive(Debug)]
enum Standing {
    Missed,
    Kept(String),
    Gone(String),
}

#[derive(Debug)]
pub struct Scored<'gold> {
    golden: &'gold Golden,
    covered: usize,
    standing: Standing,
}

#[derive(Debug)]
pub struct Tally {
    families: usize,
    found: usize,
    gone: usize,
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
            .flat_map(|golden| [golden.before.as_str(), golden.after.as_str()])
            .collect()
    }

    #[must_use]
    pub fn scored<'gold>(&'gold self, half: Half, flagged: &BTreeMap<&str, Vec<Family>>) -> Vec<Scored<'gold>> {
        self.family.iter().filter(|golden| golden.half == half).map(|golden| golden.scored(flagged)).collect()
    }
}

impl Golden {
    fn scored<'gold>(&'gold self, flagged: &BTreeMap<&str, Vec<Family>>) -> Scored<'gold> {
        let members = self.members.as_slice();
        let before = flagged.get(self.before.as_str()).map_or(&[][..], Vec::as_slice);
        let after = flagged.get(self.after.as_str()).map_or(&[][..], Vec::as_slice);
        let best = before
            .iter()
            .map(|family| (family.covering(members), family))
            .max_by_key(|(covered, family)| (*covered, std::cmp::Reverse(family.sites().len())));
        let covered = best.as_ref().map_or(0, |(covered, _family)| *covered);
        let files: BTreeSet<&str> = members.iter().map(|member| member.path.as_str()).collect();
        let found = best.map(|(_covered, family)| family.key()).filter(|_key| covered >= Family::LEAST);
        let standing = match found {
            Some(key) if after.iter().any(|later| later.key() == key && later.within(&files) >= Family::LEAST) => {
                Standing::Kept(key)
            }
            Some(key) => Standing::Gone(key),
            None => Standing::Missed,
        };
        Scored { golden: self, covered, standing }
    }
}

impl Family {
    fn covering(&self, members: &[Member]) -> usize {
        let held = |member: &&Member| {
            self.sites().iter().filter_map(|site| site.holding(&member.path)).any(|span| span.contains(&member.line))
        };
        members.iter().filter(held).count()
    }
}

impl Scored<'_> {
    #[must_use]
    pub fn tally(scored: &[Scored<'_>]) -> Tally {
        Tally {
            families: scored.len(),
            found: scored.iter().filter(|each| !matches!(each.standing, Standing::Missed)).count(),
            gone: scored.iter().filter(|each| matches!(each.standing, Standing::Gone(_))).count(),
        }
    }
}

impl fmt::Display for Scored<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Golden { pull, half, name, owner, members, .. } = self.golden;
        write!(
            formatter,
            "pipeline {half} #{pull} {name:?} (owner {}): covered {}/{}, {}",
            owner.join(","),
            self.covered,
            members.len(),
            self.standing
        )
    }
}

impl fmt::Display for Standing {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Standing::Missed => formatter.write_str("missed"),
            Standing::Kept(key) => write!(formatter, "found but kept after: {key}"),
            Standing::Gone(key) => write!(formatter, "found and gone: {key}"),
        }
    }
}

impl fmt::Display for Tally {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "pipelines: {} families, {} found, {} gone", self.families, self.found, self.gone)
    }
}
