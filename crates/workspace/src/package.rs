use std::sync::Arc;

use claims::{Item, Kin, Line, Named};
use file_ports::{Location, Naming, Part, Sight, Text};
use invariants::Ignoring;
use json_ports::Switch;
use variant_ports::Enumerated;

use crate::ignored::Ignored;
use crate::tree::{Filed, Tree};

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CrateKind {
    Library,
    Binary,
    Build,
    Tests,
    Examples,
    Benches,
}

#[derive(strum::Display, Clone, Debug, PartialEq, Eq)]
pub enum Unopted {
    #[strum(to_string = "{file} is built with no {section} section")]
    Section { file: Location, section: Section },
    #[strum(to_string = "{0} target without test, doctest and bench set false")]
    Optout(Section),
}

#[derive(Debug)]
pub struct Lacking {
    pub problem: Unopted,
    pub line: Line,
}

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Charter {
    Port,
    Plain,
}

#[derive(serde::Deserialize, strum::Display, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum Claimed {
    Crates,
    Programs,
    Protocols,
}

#[derive(Debug)]
pub struct Claim {
    pub claimed: Claimed,
    pub name: Text,
    pub path: Vec<Named>,
    pub line: Line,
}

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Expansion,
    Run,
}

#[derive(strum::VariantArray, Clone, Copy, Debug)]
pub(crate) enum Requires {
    Dependencies,
    BuildDependencies,
    DevDependencies,
}

#[derive(Debug)]
pub struct Dependency {
    pub krate: Item,
    pub line: Line,
}

#[derive(strum::VariantArray, strum::Display, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    #[strum(to_string = "[lib]")]
    Lib,
    #[strum(to_string = "[[bin]]")]
    Bin,
    #[strum(to_string = "[[test]]")]
    Test,
    #[strum(to_string = "[[example]]")]
    Example,
    #[strum(to_string = "[[bench]]")]
    Bench,
}

#[derive(strum::VariantArray, strum::Display, Clone, Copy, Debug)]
pub(crate) enum Fixed {
    #[strum(to_string = "build.rs")]
    Build,
    #[strum(to_string = "src/lib.rs")]
    Library,
    #[strum(to_string = "src/main.rs")]
    Binary,
}

#[derive(strum::VariantArray, strum::Display, Clone, Copy, Debug)]
#[strum(serialize_all = "snake_case")]
pub(crate) enum Folder {
    #[strum(to_string = "src/bin")]
    Bins,
    Tests,
    Examples,
    Benches,
}

#[derive(Clone, Debug)]
pub struct Target {
    pub path: Location,
    pub kind: CrateKind,
}

#[derive(Debug)]
pub struct Package {
    pub directory: Location,
    pub manifest: Arc<Location>,
    pub proc_macro: Switch,
    pub build_script: Switch,
    pub expands_with: Vec<Text>,
    pub declared: Vec<Target>,
    pub name: Text,
    pub krate: Item,
    pub dependencies: Vec<Dependency>,
    pub claims: Vec<Claim>,
    pub lacking: Vec<Lacking>,
}

#[derive(Debug)]
pub struct CrateRoot {
    pub target: Target,
    pub package: Arc<Package>,
}

#[derive(Debug)]
pub struct Workspace {
    pub packages: Vec<Arc<Package>>,
    pub roots: Vec<CrateRoot>,
}

impl Package {
    #[must_use]
    pub fn situated(&self, real: &Location) -> Option<CrateKind> {
        let inside = real.strip_prefix(&self.directory).ignoring(Ignored::Outside)?;
        let first = Location::from(inside.components().next()?);
        let sources = (first == Location::from(Filed::Sources)).then_some(CrateKind::Library);
        let foldered = || Folder::every().into_iter().find(|folder| Location::from(*folder) == first);
        sources.or_else(|| foldered().map(CrateKind::from))
    }

    #[must_use]
    pub fn charter(&self) -> Charter {
        match (self.claims.first(), self.proc_macro) {
            (Some(_), _) | (None, Switch::On) => Charter::Port,
            (None, Switch::Off) => Charter::Plain,
        }
    }

    #[must_use]
    pub fn declares(&self, named: &Item) -> Option<&Dependency> {
        self.dependencies.iter().find(|dependency| dependency.krate.kin(named) == Kin::Own)
    }

    pub fn built_over(&self) -> impl Iterator<Item = Item> {
        self.expands_with.iter().map(Item::packaged)
    }

    #[must_use]
    pub fn stage(&self, packages: &[Arc<Package>]) -> Stage {
        let expanded = packages
            .iter()
            .filter(|package| package.proc_macro == Switch::On)
            .flat_map(|package| package.expands_with.iter().chain([&package.name]))
            .any(|name| *name == self.name);
        if expanded { Stage::Expansion } else { Stage::Run }
    }
}

impl CrateRoot {
    pub(crate) fn among(tree: &Tree, package: &Arc<Package>) -> Vec<CrateRoot> {
        let directory = &package.directory;
        let fixed =
            Fixed::every().into_iter().map(|file| Target { path: directory.join(file), kind: CrateKind::from(file) });
        let targets = Folder::every().into_iter().flat_map(|folder| {
            let roots = folder.roots(tree, directory).into_iter();
            roots.map(|path| Target { path, kind: CrateKind::from(folder) }).collect::<Vec<Target>>()
        });
        let all = package.declared.iter().cloned().chain(fixed).chain(targets);
        all.filter(|target| tree.text(&target.path).is_some())
            .map(|target| CrateRoot { target, package: Arc::clone(package) })
            .collect()
    }
}

impl Folder {
    fn roots(self, tree: &Tree, directory: &Location) -> Vec<Location> {
        let inside = directory.join(self);
        let rust = Some(Location::from(Filed::Rust));
        let main = Location::from(Filed::Main);
        let rooted = |path: &&Location| {
            let below = path.strip_prefix(&inside).ignoring(Ignored::Outside);
            let parts: Vec<Part> = below.iter().flat_map(Location::components).collect();
            let root = match parts.as_slice() {
                [Part::Named(file)] => Some(file).filter(|named| named.name(Naming::Extension) == rust),
                [_, Part::Named(file)] => Some(file).filter(|named| **named == main),
                _deeper => None,
            };
            let dotted = |part: &Part| matches!(part, Part::Named(named) if Sight::from(named) == Sight::Dotted);
            root.is_some() && !parts.iter().any(dotted)
        };
        tree.below(&inside).filter(rooted).cloned().collect()
    }
}

impl Section {
    pub(crate) fn built(self, tree: &Tree, directory: &Location) -> Vec<Location> {
        let file = |fixed: Fixed| Some(directory.join(fixed)).filter(|root| tree.text(root).is_some());
        match self {
            Section::Bin => file(Fixed::Binary).into_iter().chain(Folder::Bins.roots(tree, directory)).collect(),
            Section::Lib | Section::Test | Section::Example | Section::Bench => {
                file(Fixed::Library).into_iter().collect()
            }
        }
    }
}

impl From<Fixed> for Location {
    fn from(file: Fixed) -> Location {
        Location::from(&Text::told(&file))
    }
}

impl From<Folder> for Location {
    fn from(folder: Folder) -> Location {
        Location::from(&Text::told(&folder))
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
