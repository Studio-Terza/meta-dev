use std::collections::BTreeMap;

use claims::{Item, Line, Named};
use file_ports::{Fit, Location, Pattern, Renaming, Text};
use json_ports::Switch;
use toml_ports::Placed;
use variant_ports::Enumerated;

use crate::package::{Claim, Claimed, CrateKind, Dependency, Fixed, Folder, Requires, Section, Target};
use crate::tree::Filed;

#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(transparent)]
struct Requirements(BTreeMap<Placed<Text>, Requirement>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Standing {
    Heading,
    Joining,
}

#[derive(Clone, Debug, serde::Deserialize)]
struct Members {
    #[serde(default, rename = "members")]
    listed: Vec<Pattern>,
    #[serde(default, rename = "exclude")]
    excluded: Vec<Pattern>,
    #[serde(default)]
    dependencies: Requirements,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) struct Cargo {
    package: Option<Packaged>,
    #[serde(rename = "workspace")]
    members: Option<Members>,
    #[serde(default)]
    dependencies: Requirements,
    #[serde(default)]
    dev_dependencies: Requirements,
    #[serde(default)]
    build_dependencies: Requirements,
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
struct Packaged {
    name: Option<Text>,
    metadata: Option<Metadata>,
}

#[derive(Debug, serde::Deserialize)]
struct Metadata {
    port: Option<Ported>,
}

#[derive(Debug, serde::Deserialize)]
struct Ported {
    #[serde(default)]
    owns: BTreeMap<Placed<Claimed>, Vec<Text>>,
}

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(untagged)]
enum Requirement {
    Versioned(Registered),
    Detailed(Detailed),
}

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(from = "Text")]
struct Registered;

#[derive(Clone, Debug, serde::Deserialize)]
struct Detailed {
    path: Option<Location>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Harness {
    Built,
    Off,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) struct Targeted {
    name: Option<Text>,
    path: Option<Location>,
    #[serde(default)]
    proc_macro: Switch,
    test: Option<Switch>,
    doctest: Option<Switch>,
    bench: Option<Switch>,
}

impl Cargo {
    pub(super) fn named(&self) -> Option<&Text> {
        self.package.as_ref().and_then(|package| package.name.as_ref())
    }

    pub(super) fn proc_macro(&self) -> Switch {
        self.lib.as_ref().map_or_default(|lib| lib.read().proc_macro)
    }

    pub(super) fn standing(&self) -> Standing {
        self.members.as_ref().map_or(Standing::Joining, |_members| Standing::Heading)
    }

    pub(super) fn admits(&self, relative: &Location) -> Fit {
        let fitting = |patterns: &[Pattern]| patterns.iter().any(|pattern| pattern.fit(relative) == Fit::Whole);
        let listed = |members: &Members| fitting(&members.listed) && !fitting(&members.excluded);
        if self.members.as_ref().is_some_and(listed) { Fit::Whole } else { Fit::Broken }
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

    pub(super) fn paths(&self) -> impl Iterator<Item = &Location> {
        let shared = self.members.as_ref().map(|members| &members.dependencies);
        let sections = [&self.dependencies, &self.dev_dependencies, &self.build_dependencies].into_iter().chain(shared);
        sections.flat_map(|listed| listed.0.values()).filter_map(Requirement::path)
    }

    pub(super) fn claims(&self, text: &Text) -> Vec<Claim> {
        let package = self.package.as_ref();
        let port = package.and_then(|inner| inner.metadata.as_ref()).and_then(|metadata| metadata.port.as_ref());
        let owns = port.into_iter().flat_map(|ported| ported.owns.iter());
        owns.flat_map(|(claimed, names)| {
            let line = Line::new(claimed.line(text));
            names.iter().map(move |name| Claim {
                claimed: *claimed.read(),
                name: name.clone(),
                path: Text::segments(&Text::identifier(name)).iter().map(Named::told).collect(),
                line,
            })
        })
        .collect()
    }

    pub(super) fn dependencies(&self, text: &Text) -> Vec<Dependency> {
        Requires::every()
            .into_iter()
            .flat_map(|section| {
                self.required(section, |name, requirement| match requirement.path() {
                    Some(_local) => None,
                    None => Some(Dependency { krate: Item::packaged(name.read()), line: Line::new(name.line(text)) }),
                })
            })
            .collect()
    }

    pub(super) fn local(&self, section: Requires) -> Vec<Text> {
        self.required(section, |name, requirement| requirement.path().map(|_local| name.read().clone()))
    }

    pub(super) fn declared(&self, directory: &Location) -> Vec<Target> {
        Section::every()
            .into_iter()
            .flat_map(|section| {
                let kind = CrateKind::from(section);
                let given = self.targets(section).iter().filter_map(|target| target.read().path.as_ref());
                given.map(|path| Target { path: directory.join(path), kind }).collect::<Vec<Target>>()
            })
            .collect()
    }

    fn required<Read>(
        &self,
        section: Requires,
        read: impl Fn(&Placed<Text>, &Requirement) -> Option<Read>,
    ) -> Vec<Read> {
        let listed = match section {
            Requires::Dependencies => &self.dependencies,
            Requires::DevDependencies => &self.dev_dependencies,
            Requires::BuildDependencies => &self.build_dependencies,
        };
        listed.0.iter().filter_map(|(name, requirement)| read(name, requirement)).collect()
    }
}

impl From<Text> for Registered {
    fn from(_version: Text) -> Registered {
        Registered
    }
}

impl Requirement {
    fn path(&self) -> Option<&Location> {
        match self {
            Requirement::Versioned(_) => None,
            Requirement::Detailed(detailed) => detailed.path.as_ref(),
        }
    }
}

impl Targeted {
    pub(super) fn harness(&self) -> Harness {
        let off = [self.test, self.doctest, self.bench].iter().all(|switch| *switch == Some(Switch::Off));
        if off { Harness::Off } else { Harness::Built }
    }

    pub(super) fn located(&self, section: Section, directory: &Location, named: &Text) -> Vec<Location> {
        let nested = directory.join(Folder::Bins).join(self.name.as_ref().unwrap_or(named));
        let rust = Renaming::AddedExtension(Text::told(&Filed::Rust));
        self.path.as_ref().map_or_else(
            || match section {
                Section::Bin => {
                    vec![directory.join(Fixed::Binary), nested.renamed(&rust), nested.join(Filed::Main)]
                }
                Section::Lib | Section::Test | Section::Example | Section::Bench => {
                    vec![directory.join(Fixed::Library)]
                }
            },
            |path| vec![directory.join(path)],
        )
    }
}
