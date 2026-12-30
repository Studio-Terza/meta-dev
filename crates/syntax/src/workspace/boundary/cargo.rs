use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use file_ports::{Location, Part, Text};
use json_ports::Switch;
use pipeline::{Stepping, Walk};
use toml_ports::{Spanned, Toml};
use variant_ports::Enumerated;

use super::super::{Charter, Feature, Fixed, Folder, Package, Read, Section, Workspace};
use super::Entry;
use crate::tree::{Site, Tree};

#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(transparent)]
struct Requirements(BTreeMap<Spanned<String>, Requirement>);

#[derive(Clone, Debug, serde::Deserialize)]
struct Members {
    #[serde(default, rename = "members")]
    listed: Vec<String>,
    #[serde(default, rename = "exclude")]
    excluded: Vec<String>,
    #[serde(default)]
    dependencies: Requirements,
}

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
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
    #[serde(default)]
    metadata: Metadata,
}

#[derive(Debug, Default, serde::Deserialize)]
struct Metadata {
    port: Option<Ported>,
    shape: Option<Declared>,
    feature: Option<Declared>,
}

#[derive(Debug, serde::Deserialize)]
struct Declared {}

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
    package: Option<String>,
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
    pub(super) fn package(&self, tree: &Tree, site: &Site, manifest: &Location, source: &Text) -> Option<Package> {
        let text = &source.to_string();
        let features =
            self.features.keys().map(|name| Feature { name: name.get_ref().clone(), line: Toml::line(name, text) });
        let package = self.package.as_ref()?;
        let named = package.name.as_deref()?;
        let directory = Workspace::directory(manifest);
        let read = Read { directory: &directory, named, text, tree };
        let port = package.metadata.port.as_ref();
        let built = [&self.dependencies, &self.build_dependencies].into_iter().flat_map(|required| &required.0);
        let depended = built.map(|(key, requirement)| {
            let renamed = match requirement {
                Requirement::Versioned(_) => None,
                Requirement::Detailed(detailed) => detailed.package.as_ref(),
            };
            Feature { name: renamed.unwrap_or(key.get_ref()).clone(), line: Toml::line(key, text) }
        });
        let listed = self.bin.iter().filter_map(|target| target.get_ref().name.clone());
        let opted = Section::VARIANTS.iter().filter_map(|section| section.opted());
        Some(Package {
            name: named.to_owned(),
            manifest: Arc::new(site.shown(manifest)),
            charter: Charter::from(&package.metadata),
            depended: depended.collect(),
            features: features.collect(),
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
}

impl Members {
    const ANY: char = '*';

    fn matching<'path>(patterns: &[String], relative: &'path Location) -> Option<&'path Location> {
        patterns.iter().find_map(|pattern| Members::matched(pattern, relative))
    }

    fn matched<'path>(pattern: &str, relative: &'path Location) -> Option<&'path Location> {
        let written = Location::from(pattern);
        let wanted: Vec<Part<'_>> = written.components().filter(|part| matches!(part, Part::Named(_))).collect();
        let found: Vec<Part<'_>> = relative.components().collect();
        let fitting = wanted.iter().zip(&found).all(|(expected, part)| {
            let letters: Vec<char> = expected.to_string().chars().collect();
            let first = Matching { positions: BTreeSet::from([0]), pattern: &letters }.widened();
            let reached = Walk::stepped(first, part.to_string().chars());
            reached.positions.contains(&letters.len())
        });
        (wanted.len() == found.len() && fitting).then_some(relative)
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

impl From<&Metadata> for Charter {
    fn from(metadata: &Metadata) -> Charter {
        match metadata {
            Metadata { feature: Some(Declared {}), .. } => Charter::Feature,
            Metadata { shape: Some(Declared {}), .. } => Charter::Shape,
            Metadata { port: Some(_), .. } => Charter::Port,
            Metadata { port: None, shape: None, feature: None } => Charter::Plain,
        }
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
        let bins = directory.join(Folder::Bins.to_string());
        let given = target.path.as_deref().map(|path| directory.join(path));
        let located = given.clone().map_or_else(
            || match section {
                Section::Bin => vec![
                    directory.join(Fixed::Binary.to_string()),
                    bins.join(format!("{name}.{}", Workspace::SOURCE_EXTENSION)),
                    bins.join(name).join(Workspace::MAIN),
                ],
                Section::Lib | Section::Test | Section::Example | Section::Bench => {
                    vec![directory.join(Fixed::Library.to_string())]
                }
            },
            |path| vec![path],
        );
        Entry { given, located, open: target.unopted().map(|_target| Toml::line(spanned, read.text)) }
    }
}
