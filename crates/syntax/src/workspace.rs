mod boundary;

use std::ffi::OsStr;
use std::sync::Arc;

use file_ports::{Location, Naming, Part};
use invariants::Ignoring;
use variant_ports::Enumerated;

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
    name: String,
    line: usize,
}

impl Feature {
    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn line(&self) -> usize {
        self.line
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Needed {
    Shipped,
    Tests,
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
    claimed: Claimed,
    name: String,
    line: usize,
}

impl Claim {
    pub(crate) fn claimed(&self) -> Claimed {
        self.claimed
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn line(&self) -> usize {
        self.line
    }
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
    name: String,
    needed: Needed,
    line: usize,
}

impl Dependency {
    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn needed(&self) -> Needed {
        self.needed
    }

    pub(crate) fn line(&self) -> usize {
        self.line
    }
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
struct Target {
    path: Location,
    kind: CrateKind,
}

#[derive(Debug)]
pub(crate) struct Package {
    directory: Location,
    name: String,
    manifest: Arc<Location>,
    features: Vec<Feature>,
    dependencies: Vec<Dependency>,
    built: Built,
    claims: Vec<Claim>,
    binaries: Vec<String>,
    expands_with: Vec<String>,
    unopted: Vec<Feature>,
    declared: Vec<Target>,
}

pub(crate) trait Listing {
    fn listed(package: &Package) -> &[Feature];
}

#[derive(Debug)]
pub(crate) struct Features;

#[derive(Debug)]
pub(crate) struct Unopted;

impl Listing for Features {
    fn listed(package: &Package) -> &[Feature] {
        &package.features
    }
}

impl Listing for Unopted {
    fn listed(package: &Package) -> &[Feature] {
        &package.unopted
    }
}

impl Package {
    pub(crate) fn directory(&self) -> &Location {
        &self.directory
    }

    pub(crate) fn crate_name(&self) -> String {
        self.name.chars().map(|letter| if letter == '-' { '_' } else { letter }).collect()
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn charter(&self) -> Charter {
        match self.claims.first() {
            Some(_claim) => Charter::Port,
            None => Charter::Plain,
        }
    }

    pub(crate) fn claims(&self) -> &[Claim] {
        &self.claims
    }

    pub(crate) fn binaries(&self) -> &[String] {
        &self.binaries
    }

    pub(crate) fn built(&self) -> Built {
        self.built
    }

    pub(crate) fn manifest(&self) -> &Arc<Location> {
        &self.manifest
    }

    pub(crate) fn dependencies(&self) -> &[Dependency] {
        &self.dependencies
    }

    pub(crate) fn built_over(&self) -> impl Iterator<Item = String> + '_ {
        self.expands_with
            .iter()
            .map(|name| name.chars().map(|letter| if letter == '-' { '_' } else { letter }).collect())
    }

    pub(crate) fn stage(&self, packages: &[Arc<Package>]) -> Stage {
        let expanders = packages.iter().filter(|package| package.built == Built::ProcMacro);
        let expanded = expanders
            .flat_map(|package| package.expands_with.iter().chain([&package.name]))
            .any(|name| *name == self.name);
        if expanded { Stage::Expansion } else { Stage::Run }
    }
}

#[derive(Debug)]
pub(crate) struct CrateRoot {
    target: Target,
    package: Arc<Package>,
}

impl CrateRoot {
    pub(crate) fn path(&self) -> &Location {
        &self.target.path
    }

    pub(crate) fn kind(&self) -> CrateKind {
        self.target.kind
    }

    pub(crate) fn package(&self) -> &Arc<Package> {
        &self.package
    }
}

#[derive(Debug)]
pub(crate) struct Workspace {
    packages: Vec<Arc<Package>>,
    roots: Vec<CrateRoot>,
}

impl Workspace {
    const SOURCE_EXTENSION: &'static str = "rs";
    const MAIN: &'static str = "main.rs";

    pub(crate) fn packages(&self) -> &[Arc<Package>] {
        &self.packages
    }

    pub(crate) fn into_roots(self) -> Vec<CrateRoot> {
        self.roots
    }

    fn directory(manifest: &Location) -> Location {
        manifest.parent().unwrap_or_default()
    }

    fn roots(tree: &Tree, package: &Arc<Package>) -> Vec<CrateRoot> {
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
