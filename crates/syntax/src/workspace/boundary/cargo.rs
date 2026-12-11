use std::collections::{BTreeMap, BTreeSet};

use file_ports::{Location, Part};
use json_ports::Switch;
use pipeline::{Stepping, Walk};
use toml_ports::Placed;
use variant_ports::Enumerated;

use super::super::{
    Built, Claim, Claimed, CrateKind, Dependency, Feature, Fixed, Folder, Requires, Section, Target, Workspace,
};

#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(transparent)]
struct Requirements(BTreeMap<Placed<String>, Requirement>);

#[derive(Clone, Debug, serde::Deserialize)]
pub(super) struct Members {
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
    features: BTreeMap<Placed<String>, Vec<String>>,
    lib: Option<Placed<Targeted>>,
    #[serde(default)]
    bin: Vec<Placed<Targeted>>,
    #[serde(default)]
    test: Vec<Placed<Targeted>>,
    #[serde(default)]
    example: Vec<Placed<Targeted>>,
    #[serde(default)]
    bench: Vec<Placed<Targeted>>,
}

#[derive(Debug, serde::Deserialize)]
pub(super) struct Packaged {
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
    owns: BTreeMap<Placed<Claimed>, Vec<String>>,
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
#[serde(rename_all = "kebab-case")]
pub(super) struct Targeted {
    name: Option<String>,
    path: Option<String>,
    #[serde(default)]
    proc_macro: Built,
    test: Option<Switch>,
    doctest: Option<Switch>,
    bench: Option<Switch>,
}

impl Cargo {
    pub(super) fn named(&self) -> Option<&str> {
        self.package.as_ref().and_then(|package| package.name.as_deref())
    }

    pub(super) fn packaged(&self) -> Option<&Packaged> {
        self.package.as_ref()
    }

    pub(super) fn grouped(&self) -> Option<&Members> {
        self.workspace.as_ref()
    }

    pub(super) fn built(&self) -> Built {
        self.lib.as_ref().map_or(Built::Plain, |lib| lib.read().proc_macro)
    }

    pub(super) fn targets(&self, section: Section) -> &[Placed<Targeted>] {
        match section {
            Section::Lib => self.lib.as_slice(),
            Section::Bin => &self.bin,
            Section::Test => &self.test,
            Section::Example => &self.example,
            Section::Bench => &self.bench,
        }
    }

    pub(super) fn paths(&self) -> impl Iterator<Item = &str> {
        let shared = self.workspace.as_ref().map(|members| &members.dependencies);
        let sections = [&self.dependencies, &self.dev_dependencies, &self.build_dependencies].into_iter().chain(shared);
        sections.flat_map(|listed| listed.0.values()).filter_map(Requirement::path)
    }

    pub(super) fn claims(&self, text: &str) -> Vec<Claim> {
        let package = self.package.as_ref();
        let port = package.and_then(|inner| inner.metadata.as_ref()).and_then(|metadata| metadata.port.as_ref());
        let owns = port.into_iter().flat_map(|ported| ported.owns.iter());
        owns.flat_map(|(claimed, names)| {
            let line = claimed.line(text);
            names.iter().map(move |name| Claim { claimed: *claimed.read(), name: name.clone(), line })
        })
        .collect()
    }

    pub(super) fn dependencies(&self, text: &str) -> Vec<Dependency> {
        Requires::VARIANTS
            .iter()
            .flat_map(|section| {
                let foreign = self.required(*section).0.iter().filter(|(_, requirement)| requirement.path().is_none());
                foreign
                    .map(|(name, _)| Dependency {
                        name: name.read().chars().map(|letter| if letter == '-' { '_' } else { letter }).collect(),
                        line: name.line(text),
                    })
                    .collect::<Vec<Dependency>>()
            })
            .collect()
    }

    pub(super) fn features(&self, text: &str) -> Vec<Feature> {
        self.features.keys().map(|name| Feature { name: name.read().clone(), line: name.line(text) }).collect()
    }

    pub(super) fn local(&self, section: Requires) -> Vec<String> {
        let listed = self.required(section).0.iter();
        listed.filter_map(|(name, requirement)| requirement.path().map(|_| name.read().clone())).collect()
    }

    pub(super) fn binaries(&self, named: &str) -> Vec<String> {
        let listed = self.bin.iter().filter_map(|target| target.read().name.as_deref());
        [named].into_iter().chain(listed).map(str::to_owned).collect()
    }

    pub(super) fn declared(&self, directory: &Location) -> Vec<Target> {
        Section::VARIANTS
            .iter()
            .flat_map(|section| {
                let kind = CrateKind::from(*section);
                let given = self.targets(*section).iter().filter_map(|target| target.read().path.as_deref());
                given.map(|path| Target { path: directory.join(path), kind }).collect::<Vec<Target>>()
            })
            .collect()
    }

    fn required(&self, section: Requires) -> &Requirements {
        match section {
            Requires::Dependencies => &self.dependencies,
            Requires::DevDependencies => &self.dev_dependencies,
            Requires::BuildDependencies => &self.build_dependencies,
        }
    }
}

impl Members {
    const ANY: char = '*';

    pub(super) fn admits(&self, relative: &Location) -> Option<&String> {
        let excluded = Members::matching(&self.excluded, relative);
        Members::matching(&self.listed, relative).filter(|_| excluded.is_none())
    }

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
    pub(super) fn unopted(&self) -> Option<&Targeted> {
        let opted = [self.test, self.doctest, self.bench].iter().all(|switch| *switch == Some(Switch::Off));
        (!opted).then_some(self)
    }

    pub(super) fn located(&self, section: Section, directory: &Location, named: &str) -> Vec<Location> {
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
