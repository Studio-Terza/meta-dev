use std::collections::{BTreeMap, BTreeSet};

use file_ports::{Location, Part};
use json_ports::Switch;
use pipeline::{Stepping, Walk};
use toml_ports::{Spanned, Toml};

use super::super::{Feature, Fixed, Folder, Read, Section, Workspace};
use super::Entry;

#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(transparent)]
struct Requirements(BTreeMap<String, Requirement>);

#[derive(Clone, Debug, serde::Deserialize)]
struct Members {
    #[serde(default, rename = "members")]
    listed: Vec<String>,
    #[serde(default, rename = "exclude")]
    excluded: Vec<String>,
    #[serde(default)]
    dependencies: Requirements,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) struct Cargo {
    package: Option<Packaged>,
    workspace: Option<Members>,
    #[serde(default)]
    dependencies: Requirements,
    #[serde(default)]
    dev_dependencies: Requirements,
    #[serde(default)]
    build_dependencies: Requirements,
    #[serde(default)]
    features: BTreeMap<Spanned<String>, Vec<String>>,
    lib: Option<Spanned<Targeted>>,
    #[serde(default)]
    bin: Vec<Spanned<Targeted>>,
    #[serde(default)]
    test: Vec<Spanned<Targeted>>,
    #[serde(default)]
    example: Vec<Spanned<Targeted>>,
    #[serde(default)]
    bench: Vec<Spanned<Targeted>>,
}

#[derive(Debug, serde::Deserialize)]
struct Packaged {
    name: Option<String>,
    metadata: Option<Metadata>,
}

#[derive(Debug, serde::Deserialize)]
struct Metadata {
    port: Option<Ported>,
}

#[derive(Debug, serde::Deserialize)]
struct Ported {
    #[serde(default)]
    owns: BTreeMap<String, Vec<String>>,
}

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(untagged)]
enum Requirement {
    Versioned(Registered),
    Detailed(Detailed),
}

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(from = "String")]
struct Registered;

#[derive(Clone, Debug, serde::Deserialize)]
struct Detailed {
    path: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
struct Targeted {
    name: Option<String>,
    path: Option<String>,
    test: Option<Switch>,
    doctest: Option<Switch>,
    bench: Option<Switch>,
}

impl Cargo {
    pub(super) fn named(&self) -> Option<&str> {
        self.package.as_ref().and_then(|package| package.name.as_deref())
    }

    pub(super) fn members(&self) -> Option<&[String]> {
        self.workspace.as_ref().map(|members| members.listed.as_slice())
    }

    pub(super) fn admits(&self, relative: &Location) -> Option<&String> {
        let members = self.workspace.as_ref()?;
        let excluded = Members::matching(&members.excluded, relative);
        Members::matching(&members.listed, relative).filter(|_| excluded.is_none())
    }

    pub(super) fn entries(&self, section: Section, read: Read<'_>) -> Vec<Entry> {
        let targets: &[Spanned<Targeted>] = match section {
            Section::Lib => self.lib.as_slice(),
            Section::Bin => &self.bin,
            Section::Test => &self.test,
            Section::Example => &self.example,
            Section::Bench => &self.bench,
        };
        let entered = targets.iter().map(|spanned| {
            let target = spanned.get_ref();
            Entry {
                given: target.path.as_deref().map(|path| read.directory.join(path)),
                located: target.located(section, read),
                open: target.unopted().map(|_target| Toml::line(spanned, read.text)),
            }
        });
        entered.collect()
    }

    pub(super) fn paths(&self) -> impl Iterator<Item = &str> {
        let shared = self.workspace.as_ref().map(|members| &members.dependencies);
        let sections = [&self.dependencies, &self.dev_dependencies, &self.build_dependencies].into_iter().chain(shared);
        sections.flat_map(|listed| listed.0.values()).filter_map(Requirement::path)
    }

    pub(super) fn claims(&self) -> Vec<String> {
        let package = self.package.as_ref();
        let port = package.and_then(|inner| inner.metadata.as_ref()).and_then(|metadata| metadata.port.as_ref());
        port.map_or_default(|ported| ported.owns.values().flatten().cloned().collect())
    }

    pub(super) fn features(&self, text: &str) -> Vec<Feature> {
        let named = self.features.keys();
        named.map(|name| Feature { name: name.get_ref().clone(), line: Toml::line(name, text) }).collect()
    }

    pub(super) fn binaries(&self, named: &str) -> Vec<String> {
        let listed = self.bin.iter().filter_map(|target| target.get_ref().name.as_deref());
        [named].into_iter().chain(listed).map(str::to_owned).collect()
    }
}

impl Members {
    const ANY: char = '*';

    fn matching<'list>(patterns: &'list [String], relative: &Location) -> Option<&'list String> {
        patterns.iter().find(|pattern| Members::matches(pattern, relative).is_some())
    }

    fn matches<'pattern>(pattern: &'pattern str, relative: &Location) -> Option<&'pattern str> {
        let written = Location::from(pattern);
        let wanted: Vec<Part<'_>> = written.components().filter(|part| matches!(part, Part::Named(_))).collect();
        let found: Vec<Part<'_>> = relative.components().collect();
        let fitting = wanted.iter().zip(&found).all(|(expected, part)| {
            let letters: Vec<char> = expected.as_os_str().to_string_lossy().chars().collect();
            let spelled: Vec<char> = part.as_os_str().to_string_lossy().chars().collect();
            Members::fits(&letters, &spelled).is_some()
        });
        (wanted.len() == found.len() && fitting).then_some(pattern)
    }

    fn fits<'text>(pattern: &[char], text: &'text [char]) -> Option<&'text [char]> {
        let first = Matching { positions: BTreeSet::from([0]), pattern }.widened();
        let reached = Walk::stepped(first, text.iter().copied());
        reached.positions.contains(&pattern.len()).then_some(text)
    }
}

#[derive(Debug)]
struct Matching<'pattern> {
    positions: BTreeSet<usize>,
    pattern: &'pattern [char],
}

impl<'pattern> Matching<'pattern> {
    fn widened(self) -> Matching<'pattern> {
        let Matching { positions, pattern } = self;
        let starred = |at: &usize| pattern.get(*at) == Some(&Members::ANY);
        let skips: Vec<usize> = positions
            .iter()
            .flat_map(|at| (*at..pattern.len()).take_while(|next| starred(next)).map(|star| star + 1))
            .collect();
        Matching { positions: positions.iter().copied().chain(skips).collect(), pattern }
    }
}

impl<'pattern> Stepping for Matching<'pattern> {
    type Item = char;

    fn stepped(self, letter: char) -> Matching<'pattern> {
        let Matching { positions, pattern } = self;
        let stepped = positions.iter().filter_map(|at| match pattern.get(*at) {
            Some(&Members::ANY) => Some(*at),
            Some(expected) if *expected == letter => Some(at + 1),
            Some(_) | None => None,
        });
        Matching { positions: stepped.collect(), pattern }.widened()
    }
}

impl From<String> for Registered {
    fn from(_version: String) -> Registered {
        Registered
    }
}

impl Requirement {
    fn path(&self) -> Option<&str> {
        match self {
            Requirement::Versioned(_) => None,
            Requirement::Detailed(detailed) => detailed.path.as_deref(),
        }
    }
}

impl Targeted {
    fn unopted(&self) -> Option<&Targeted> {
        let opted = [self.test, self.doctest, self.bench].iter().all(|switch| *switch == Some(Switch::Off));
        (!opted).then_some(self)
    }

    fn located(&self, section: Section, read: Read<'_>) -> Vec<Location> {
        let Read { directory, named, .. } = read;
        let name = self.name.as_deref().unwrap_or(named);
        let bins = directory.join(Folder::Bins.spelled());
        self.path.as_deref().map_or_else(
            || match section {
                Section::Bin => vec![
                    directory.join(Fixed::Binary.spelled()),
                    bins.join(format!("{name}.{}", Workspace::SOURCE_EXTENSION)),
                    bins.join(name).join(Workspace::MAIN),
                ],
                Section::Lib | Section::Test | Section::Example | Section::Bench => {
                    vec![directory.join(Fixed::Library.spelled())]
                }
            },
            |path| vec![directory.join(path)],
        )
    }
}
