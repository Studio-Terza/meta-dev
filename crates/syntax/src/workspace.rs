mod boundary;

use std::ffi::OsStr;
use std::sync::Arc;

use file_ports::{Location, Naming, Part};
use invariants::Ignoring;
use variant_ports::Enumerated;

use crate::claims::Item;
use crate::finding::{Finding, Found, Line};
use crate::ignored::Ignored;
use crate::tree::Tree;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CrateKind {
    Library,
    Binary,
    Build,
    Tests,
    Examples,
    Benches,
}

#[derive(Debug)]
pub(crate) struct Feature {
    pub name: String,
    pub line: Line,
}

#[derive(serde::Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(from = "bool")]
pub(crate) enum Built {
    #[default]
    Plain,
    ProcMacro,
}

impl From<bool> for Built {
    fn from(expands: bool) -> Built {
        if expands { Built::ProcMacro } else { Built::Plain }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Charter {
    Port,
    Plain,
}

#[derive(serde::Deserialize, strum::IntoStaticStr, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub(crate) enum Claimed {
    Crates,
    Programs,
    Protocols,
}

#[derive(Debug)]
pub(crate) struct Claim {
    pub claimed: Claimed,
    pub name: String,
    pub path: Vec<String>,
    pub line: Line,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Stage {
    Expansion,
    Run,
}

#[derive(strum::VariantArray, Clone, Copy, Debug)]
enum Requires {
    Dependencies,
    BuildDependencies,
    DevDependencies,
}

#[derive(Debug)]
pub(crate) struct Dependency {
    pub krate: Item,
    pub line: Line,
}

#[derive(strum::VariantArray, strum::IntoStaticStr, Clone, Copy, Debug)]
#[strum(serialize_all = "snake_case")]
enum Section {
    Lib,
    Bin,
    Test,
    Example,
    Bench,
}

#[derive(strum::VariantArray, strum::IntoStaticStr, Clone, Copy, Debug)]
enum Fixed {
    #[strum(serialize = "build.rs")]
    Build,
    #[strum(serialize = "src/lib.rs")]
    Library,
    #[strum(serialize = "src/main.rs")]
    Binary,
}

#[derive(strum::VariantArray, strum::IntoStaticStr, strum::EnumString, Clone, Copy, Debug)]
#[strum(serialize_all = "snake_case")]
pub(crate) enum Folder {
    #[strum(serialize = "src/bin")]
    Bins,
    Tests,
    Examples,
    Benches,
}

#[derive(Clone, Copy, Debug)]
struct Read<'manifest> {
    directory: &'manifest Location,
    named: &'manifest str,
}

#[derive(Clone, Debug)]
pub(crate) struct Target {
    pub path: Location,
    pub kind: CrateKind,
}

#[derive(Debug)]
pub(crate) struct Package {
    pub directory: Location,
    pub manifest: Arc<Location>,
    pub built: Built,
    pub expands_with: Vec<String>,
    pub declared: Vec<Target>,
    pub name: String,
    pub features: Vec<Feature>,
    pub dependencies: Vec<Dependency>,
    pub claims: Vec<Claim>,
    pub unopted: Vec<Feature>,
}

impl Package {
    pub(crate) fn krate(&self) -> Item {
        Item::krate(&self.name)
    }

    pub(crate) fn inside(&self, real: &Location) -> Option<Location> {
        real.strip_prefix(&self.directory).ignoring(Ignored::Outside)
    }

    pub(crate) fn expander(&self) -> Option<&Package> {
        Some(self).filter(|package| package.built == Built::ProcMacro)
    }

    pub(crate) fn flagged(&self, headline: &'static str, found: Found) -> Finding {
        found.in_file(headline, &self.manifest)
    }

    pub(crate) fn charter(&self) -> Charter {
        match self.claims.first() {
            Some(_claim) => Charter::Port,
            None => Charter::Plain,
        }
    }

    pub(crate) fn declares(&self, named: &Item) -> Option<Item> {
        let mut declared = self.dependencies.iter().map(|dependency| &dependency.krate);
        declared.find(|krate| krate.sibling(named).is_some()).cloned()
    }

    pub(crate) fn built_over(&self) -> impl Iterator<Item = Item> {
        self.expands_with.iter().map(|name| Item::krate(name))
    }

    pub(crate) fn stage(&self, packages: &[Arc<Package>]) -> Stage {
        let expanded = packages
            .iter()
            .filter_map(|package| package.expander())
            .flat_map(|package| package.expands_with.iter().chain([&package.name]))
            .any(|name| *name == self.name);
        if expanded { Stage::Expansion } else { Stage::Run }
    }
}

#[derive(Debug)]
pub(crate) struct CrateRoot {
    pub target: Target,
    pub package: Arc<Package>,
}

#[derive(Debug)]
pub(crate) struct Workspace {
    pub packages: Vec<Arc<Package>>,
    pub roots: Vec<CrateRoot>,
}

impl CrateRoot {
    fn among(tree: &Tree, package: &Arc<Package>) -> Vec<CrateRoot> {
        let directory = &package.directory;
        let fixed = Fixed::VARIANTS
            .iter()
            .map(|file| Target { path: directory.join(file.spelled()), kind: CrateKind::from(*file) });
        let targets = Folder::VARIANTS.iter().flat_map(|folder| {
            let inside = directory.join(folder.spelled());
            let roots = tree.below(&inside).filter(|path| Workspace::target_root(&inside, path).is_some());
            roots.map(|path| Target { path: path.clone(), kind: CrateKind::from(*folder) }).collect::<Vec<Target>>()
        });
        let all = package.declared.iter().cloned().chain(fixed).chain(targets);
        all.filter(|target| tree.text(&target.path).is_some())
            .map(|target| CrateRoot { target, package: Arc::clone(package) })
            .collect()
    }
}

impl Workspace {
    const SOURCE_EXTENSION: &'static str = "rs";
    const MAIN: &'static str = "main.rs";

    fn directory(manifest: &Location) -> Location {
        manifest.parent().unwrap_or_default()
    }

    fn target_root(folder: &Location, path: &Location) -> Option<Location> {
        let inside = path.strip_prefix(folder).ignoring(Ignored::Outside)?;
        let parts: Vec<Part<'_>> = inside.components().collect();
        match parts.as_slice() {
            [Part::Named(file)] => Some(Location::new(file))
                .filter(|root| root.name(Naming::Extension) == Some(OsStr::new(Workspace::SOURCE_EXTENSION))),
            [_, Part::Named(main)] => Some(Location::new(main)).filter(|root| root.as_os_str() == Workspace::MAIN),
            _ => None,
        }
    }
}

impl Section {
    fn built(self, tree: &Tree, directory: &Location) -> Vec<Location> {
        let file = |relative: &str| tree.text(&directory.join(relative)).map(|_| directory.join(relative));
        match self {
            Section::Bin => {
                let bins = directory.join(Folder::Bins.spelled());
                let nested: Vec<Location> =
                    tree.below(&bins).filter(|path| Workspace::target_root(&bins, path).is_some()).cloned().collect();
                file(Fixed::Binary.spelled()).into_iter().chain(nested).collect()
            }
            Section::Lib | Section::Test | Section::Example | Section::Bench => {
                file(Fixed::Library.spelled()).into_iter().collect()
            }
        }
    }

    fn key(self) -> &'static str {
        self.into()
    }

    fn opted(self) -> Option<Section> {
        match self {
            Section::Lib | Section::Bin => Some(self),
            Section::Test | Section::Example | Section::Bench => None,
        }
    }

    fn shown(self) -> String {
        match self {
            Section::Lib => format!("[{}]", self.key()),
            Section::Bin | Section::Test | Section::Example | Section::Bench => format!("[[{}]]", self.key()),
        }
    }
}

impl Fixed {
    fn spelled(self) -> &'static str {
        self.into()
    }
}

impl Folder {
    fn spelled(self) -> &'static str {
        self.into()
    }
}

impl From<Section> for CrateKind {
    fn from(section: Section) -> CrateKind {
        match section {
            Section::Lib => CrateKind::Library,
            Section::Bin => CrateKind::Binary,
            Section::Test => CrateKind::Tests,
            Section::Example => CrateKind::Examples,
            Section::Bench => CrateKind::Benches,
        }
    }
}

impl From<Fixed> for CrateKind {
    fn from(file: Fixed) -> CrateKind {
        match file {
            Fixed::Build => CrateKind::Build,
            Fixed::Library => CrateKind::Library,
            Fixed::Binary => CrateKind::Binary,
        }
    }
}

impl From<Folder> for CrateKind {
    fn from(folder: Folder) -> CrateKind {
        match folder {
            Folder::Bins => CrateKind::Binary,
            Folder::Tests => CrateKind::Tests,
            Folder::Examples => CrateKind::Examples,
            Folder::Benches => CrateKind::Benches,
        }
    }
}
