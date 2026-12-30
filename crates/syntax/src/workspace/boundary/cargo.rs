use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use file_ports::{Location, Part};
use json_ports::Switch;
use pipeline::{Stepping, Walk};
use toml_ports::{Spanned, Toml};
use variant_ports::Enumerated;

use super::super::{Feature, Fixed, Folder, Package, Read, Section, Workspace};
use super::Entry;
use crate::tree::{Site, Tree};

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
    pub(super) fn package(&self, tree: &Tree, site: &Site, manifest: &Location, text: &str) -> Option<Package> {
        let package = self.package.as_ref()?;
        let named = package.name.as_deref()?;
        let directory = Workspace::directory(manifest);
        let read = Read { directory: &directory, named, text, tree };
        let port = package.metadata.as_ref().and_then(|metadata| metadata.port.as_ref());
        let listed = self.bin.iter().filter_map(|target| target.get_ref().name.clone());
        let opted = Section::VARIANTS.iter().filter_map(|section| section.opted());
        Some(Package {
            name: named.to_owned(),
            manifest: Arc::new(site.shown(manifest)),
            features: self.features(text),
            claims: port.map_or_default(|ported| ported.owns.values().flatten().cloned().collect()),
            binaries: [named.to_owned()].into_iter().chain(listed).collect(),
            unopted: opted.flat_map(|section| section.unopted(self, read)).collect(),
            declared: Section::VARIANTS.iter().flat_map(|section| section.declared(self, read)).collect(),
            directory: directory.clone(),
        })
    }

    pub(super) fn packaged(&self) -> Option<&Cargo> {
        self.package.as_ref().and_then(|package| package.name.as_ref()).map(|_name| self)
    }

    pub(super) fn rooted(&self) -> Option<&Cargo> {
        self.workspace.as_ref().map(|_members| self)
    }

    pub(super) fn admits(&self, relative: &Location) -> Option<&Cargo> {
        let members = self.workspace.as_ref()?;
        let excluded = Members::matching(&members.excluded, relative);
        Members::matching(&members.listed, relative).filter(|_| excluded.is_none()).map(|_pattern| self)
    }

    pub(super) fn entries(&self, section: Section, read: Read<'_>) -> Vec<Entry> {
        let targets: &[Spanned<Targeted>] = match section {
            Section::Lib => self.lib.as_slice(),
            Section::Bin => &self.bin,
            Section::Test => &self.test,
            Section::Example => &self.example,
            Section::Bench => &self.bench,
        };
        targets.iter().map(|spanned| Targeted::entry(spanned, section, read)).collect()
    }

    pub(super) fn depended(&self, directory: &Location) -> Vec<Location> {
        let shared = self.workspace.as_ref().map(|members| &members.dependencies);
        let sections = [&self.dependencies, &self.dev_dependencies, &self.build_dependencies].into_iter().chain(shared);
        let required = sections.flat_map(|listed| listed.0.values());
        required.filter_map(|requirement| requirement.within(directory)).collect()
    }

    fn features(&self, text: &str) -> Vec<Feature> {
        let named = self.features.keys();
        named.map(|name| Feature { name: name.get_ref().clone(), line: Toml::line(name, text) }).collect()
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
            let letters: Vec<char> = expected.to_string().chars().collect();
            let spelled: Vec<char> = part.to_string().chars().collect();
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
    fn within(&self, directory: &Location) -> Option<Location> {
        match self {
            Requirement::Versioned(_) => None,
            Requirement::Detailed(detailed) => detailed.path.as_deref().map(|path| directory.join(path).normalized()),
        }
    }
}

impl Targeted {
    fn unopted(&self) -> Option<&Targeted> {
        let opted = [self.test, self.doctest, self.bench].iter().all(|switch| *switch == Some(Switch::Off));
        (!opted).then_some(self)
    }

    fn entry(spanned: &Spanned<Targeted>, section: Section, read: Read<'_>) -> Entry {
        let target = spanned.get_ref();
        let Read { directory, named, .. } = read;
        let name = target.name.as_deref().unwrap_or(named);
        let bins = directory.join(Folder::Bins.spelled());
        let given = target.path.as_deref().map(|path| directory.join(path));
        let located = given.clone().map_or_else(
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
            |path| vec![path],
        );
        Entry { given, located, open: target.unopted().map(|_target| Toml::line(spanned, read.text)) }
    }
}
