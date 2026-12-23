mod boundary;

use std::sync::Arc;

use file_ports::{Location, Naming, Part, Text};
use invariants::Ignoring;
use json_ports::Switch;
use variant_ports::Enumerated;

use crate::claims::{Item, Kin};
use crate::finding::{Finding, Found, Line};
use crate::ignored::Ignored;
use crate::named::Named;
use crate::rule::Rule;
use crate::tree::{Filed, Tree};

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
    pub name: Text,
    pub line: Line,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Charter {
    Port,
    Plain,
}

#[derive(serde::Deserialize, strum::Display, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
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
    pub name: Text,
    pub path: Vec<Named>,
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

#[derive(strum::VariantArray, strum::Display, Clone, Copy, Debug)]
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
    named: &'manifest Text,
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
    pub proc_macro: Switch,
    pub expands_with: Vec<Text>,
    pub declared: Vec<Target>,
    pub name: Text,
    pub krate: Item,
    pub dependencies: Vec<Dependency>,
    pub claims: Vec<Claim>,
    pub unopted: Vec<Feature>,
}

impl Package {
    pub(crate) fn inside(&self, real: &Location) -> Option<Location> {
        real.strip_prefix(&self.directory).ignoring(Ignored::Outside)
    }

    pub(crate) fn flagged(&self, rule: Rule, found: Found) -> Finding {
        found.in_file(rule, &self.manifest)
    }

    pub(crate) fn charter(&self) -> Charter {
        match (self.claims.first(), self.proc_macro) {
            (Some(_), _) | (None, Switch::On) => Charter::Port,
            (None, Switch::Off) => Charter::Plain,
        }
    }

    pub(crate) fn declares(&self, named: &Item) -> Option<Item> {
        let mut declared = self.dependencies.iter().map(|dependency| &dependency.krate);
        declared.find(|krate| krate.kin(named) == Kin::Own).cloned()
    }

    pub(crate) fn built_over(&self) -> impl Iterator<Item = Item> {
        self.expands_with.iter().map(Item::krate)
    }

    pub(crate) fn stage(&self, packages: &[Arc<Package>]) -> Stage {
        let expanded = packages
            .iter()
            .filter(|package| package.proc_macro == Switch::On)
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
        let fixed =
            Fixed::every().into_iter().map(|file| Target { path: directory.join(file), kind: CrateKind::from(file) });
        let targets = Folder::every().into_iter().flat_map(|folder| {
            let inside = directory.join(folder);
            let roots = tree.below(&inside).filter(|path| Workspace::target_root(&inside, path).is_some());
            roots.map(|path| Target { path: path.clone(), kind: CrateKind::from(folder) }).collect::<Vec<Target>>()
        });
        let all = package.declared.iter().cloned().chain(fixed).chain(targets);
        all.filter(|target| tree.text(&target.path).is_some())
            .map(|target| CrateRoot { target, package: Arc::clone(package) })
            .collect()
    }
}

impl Workspace {
    fn directory(manifest: &Location) -> Location {
        manifest.parent().unwrap_or_default()
    }

    fn target_root(folder: &Location, path: &Location) -> Option<Location> {
        let inside = path.strip_prefix(folder).ignoring(Ignored::Outside)?;
        let parts: Vec<Part> = inside.components().collect();
        let root = match parts.as_slice() {
            [Part::Named(file)] => (file.name(Naming::Extension) == Some(Location::from(Filed::Rust))).then_some(file),
            [_, Part::Named(main)] => (*main == Location::from(Filed::Main)).then_some(main),
            _ => None,
        };
        root.cloned()
    }
}

impl Section {
    fn built(self, tree: &Tree, directory: &Location) -> Vec<Location> {
        let file = |fixed: Fixed| Some(directory.join(fixed)).filter(|root| tree.text(root).is_some());
        match self {
            Section::Bin => {
                let bins = directory.join(Folder::Bins);
                let nested: Vec<Location> =
                    tree.below(&bins).filter(|path| Workspace::target_root(&bins, path).is_some()).cloned().collect();
                file(Fixed::Binary).into_iter().chain(nested).collect()
            }
            Section::Lib | Section::Test | Section::Example | Section::Bench => {
                file(Fixed::Library).into_iter().collect()
            }
        }
    }

    fn shown(self) -> Text {
        match self {
            Section::Lib => Text::told(&format_args!("[{self}]")),
            Section::Bin | Section::Test | Section::Example | Section::Bench => Text::told(&format_args!("[[{self}]]")),
        }
    }
}

impl From<Fixed> for Location {
    fn from(file: Fixed) -> Location {
        Location::from(<&str>::from(file))
    }
}

impl From<Folder> for Location {
    fn from(folder: Folder) -> Location {
        Location::from(<&str>::from(folder))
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
