mod boundary;

use std::sync::Arc;

use file_ports::{Line, Location, Naming, Part};
use invariants::Ignoring;
use pipeline::Measure;
use variant_ports::Enumerated;

pub(crate) use boundary::Listed;

use crate::finding::{Findings, Found};
use crate::headline::Headline;
use crate::ignored::Ignored;
use crate::judged::Judged;
use crate::lints::{FeatureEdges, NoTestOnlyApi, TargetOptouts};
use crate::reading::{Module, Reader};
use crate::source::Ported;
use crate::tree::{Presence, Tree};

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
struct Feature {
    name: String,
    line: Line,
}

#[derive(strum::VariantArray, strum::Display, Clone, Copy, Debug)]
enum Section {
    #[strum(serialize = "[lib]")]
    Lib,
    #[strum(serialize = "[[bin]]")]
    Bin,
    #[strum(serialize = "[[test]]")]
    Test,
    #[strum(serialize = "[[example]]")]
    Example,
    #[strum(serialize = "[[bench]]")]
    Bench,
}

#[derive(strum::VariantArray, strum::Display, Clone, Copy, Debug)]
enum Fixed {
    #[strum(serialize = "build.rs")]
    Build,
    #[strum(serialize = "src/lib.rs")]
    Library,
    #[strum(serialize = "src/main.rs")]
    Binary,
}

#[derive(strum::VariantArray, strum::Display, Clone, Copy, Debug)]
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
    text: &'manifest str,
    tree: &'manifest Tree,
}

#[derive(Clone, Debug)]
pub(crate) struct Target {
    path: Location,
    kind: CrateKind,
}

#[derive(Clone, Copy, Debug)]
enum Charter {
    Port,
    Shape,
    Feature,
    Plain,
}

#[derive(Debug)]
pub(crate) struct Package {
    directory: Location,
    name: String,
    manifest: Arc<Location>,
    charter: Charter,
    depended: Vec<Feature>,
    features: Vec<Feature>,
    claims: Vec<String>,
    binaries: Vec<String>,
    unopted: Vec<Feature>,
    declared: Vec<Target>,
}

impl Target {
    pub(crate) fn within(folder: &Location, path: &Location, kind: CrateKind) -> Option<Target> {
        let inside = path.strip_prefix(folder).ignoring(Ignored::Outside)?;
        let parts: Vec<Part<'_>> = inside.components().collect();
        let rooted = match parts.as_slice() {
            [Part::Named(_file)] => inside.name(Naming::Extension) == Some(Location::from(Workspace::SOURCE_EXTENSION)),
            [_, Part::Named(main)] => *main == Workspace::MAIN,
            _ => false,
        };
        rooted.then(|| Target { path: path.clone(), kind })
    }
}

impl Package {
    const BUILT: &'static str = "CARGO_BIN_EXE_";
    const SOURCE: &'static str = "src";

    pub(crate) fn named(&self, name: &str) -> Option<&Package> {
        (self.name == name).then_some(self)
    }

    pub(crate) fn claimed(&self) -> Option<Ported> {
        self.claims.first().map(|_claim| Ported::Package)
    }

    pub(crate) fn building(&self, variable: &str) -> Option<&Package> {
        let built = self.binaries.iter().any(|binary| variable == format!("{}{binary}", Package::BUILT));
        built.then_some(self)
    }

    pub(crate) fn kind(&self, real: &Location) -> Option<CrateKind> {
        let inside = real.strip_prefix(&self.directory).ignoring(Ignored::Outside)?;
        let top = inside.components().next()?.to_string();
        if top == Package::SOURCE {
            Some(CrateKind::Library)
        } else {
            Folder::VARIANTS.iter().find(|folder| folder.to_string() == top).copied().map(CrateKind::from)
        }
    }

    pub(crate) fn housing(&self, path: &Location) -> Option<&Package> {
        self.reaching(&self.directory.join(path.clone()))
    }

    pub(crate) fn reaching(&self, path: &Location) -> Option<&Package> {
        let inside = path.strip_prefix(&self.directory).ignoring(Ignored::Outside)?;
        let mut depths = inside.components().scan(Some(0_usize), |depth, step| {
            *depth = depth.and_then(|at| match step {
                Part::Up => at.checked_sub(1),
                Part::Named(_) => at.checked_add(1),
                Part::Current => Some(at),
                Part::Root => None,
            });
            Some(*depth)
        });
        depths.all(|depth| depth.is_some()).then_some(self)
    }

    pub(crate) fn found(&self, headline: Headline, found: impl IntoIterator<Item = Found>) -> Findings {
        Findings::found(headline, &self.manifest, found)
    }

    fn beside(&self) -> Option<&Package> {
        match self.charter {
            Charter::Port | Charter::Shape => None,
            Charter::Feature | Charter::Plain => Some(self),
        }
    }

    pub(crate) fn audited(&self, packages: &[Arc<Package>]) -> Findings {
        let asked = match self.charter {
            Charter::Feature => self.depended.as_slice(),
            Charter::Port | Charter::Shape | Charter::Plain => &[],
        };
        let astray = asked.iter().filter_map(|needed| {
            let beside = packages.iter().find_map(|package| package.named(&needed.name)?.beside())?;
            Some(Found::at(needed.line, &beside.name, FeatureEdges::FIX))
        });
        let tested = self.features.iter().filter_map(|feature| NoTestOnlyApi::feature(feature.line, &feature.name));
        let open = self.unopted.iter().map(|target| Found::at(target.line, &target.name, TargetOptouts::FIX));
        let targets = self.found(Headline::NoTestOnlyApi, tested).joined(self.found(Headline::TargetOptouts, open));
        targets.joined(self.found(Headline::FeatureEdges, astray))
    }
}

#[derive(Debug)]
pub(crate) struct CrateRoot {
    target: Target,
    package: Arc<Package>,
}

impl From<CrateRoot> for Module {
    fn from(root: CrateRoot) -> Module {
        Module::root(root.target.path, root.target.kind, root.package)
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

    pub(crate) fn judged(self, reader: &Reader<'_>) -> Judged {
        reader.read(self.roots.into_iter().map(Module::from).collect()).judged(&self.packages)
    }

    fn directory(manifest: &Location) -> Location {
        manifest.parent().unwrap_or_default()
    }

    fn roots(tree: &Tree, package: &Arc<Package>) -> Vec<CrateRoot> {
        let directory = &package.directory;
        let fixed = Fixed::VARIANTS
            .iter()
            .map(|file| Target { path: directory.join(file.to_string()), kind: CrateKind::from(*file) });
        let targets = Folder::VARIANTS
            .iter()
            .flat_map(|folder| tree.targets(&directory.join(folder.to_string()), CrateKind::from(*folder)));
        let all = package.declared.iter().cloned().chain(fixed).chain(targets);
        all.filter(|target| tree.file(&target.path) == Presence::Held)
            .map(|target| CrateRoot { target, package: Arc::clone(package) })
            .collect()
    }
}

impl Section {
    fn built(self, tree: &Tree, directory: &Location) -> Vec<Target> {
        let file = |fixed: Fixed| {
            let target = Target { path: directory.join(fixed.to_string()), kind: CrateKind::from(fixed) };
            Some(target).filter(|held| tree.file(&held.path) == Presence::Held)
        };
        match self {
            Section::Bin => {
                let nested = tree.targets(&directory.join(Folder::Bins.to_string()), CrateKind::Binary);
                file(Fixed::Binary).into_iter().chain(nested).collect()
            }
            Section::Lib | Section::Test | Section::Example | Section::Bench => {
                file(Fixed::Library).into_iter().collect()
            }
        }
    }

    fn opted(self) -> Option<Section> {
        match self {
            Section::Lib | Section::Bin => Some(self),
            Section::Test | Section::Example | Section::Bench => None,
        }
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
