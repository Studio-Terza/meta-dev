mod boundary;

use std::ffi::OsStr;
use std::sync::Arc;

use file_ports::{Location, Naming, Part};
use invariants::Ignoring;
use pipeline::Measure;
use variant_ports::Enumerated;

pub(crate) use boundary::Listed;

use crate::finding::{Findings, Found};
use crate::ignored::Ignored;
use crate::judged::Judged;
use crate::lint::Lint;
use crate::lints::{NoTestOnlyApi, TargetOptouts};
use crate::reading::{Module, Reader};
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
struct Feature {
    name: String,
    line: usize,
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
    text: &'manifest str,
}

#[derive(Clone, Debug)]
pub(crate) struct Target {
    path: Location,
    kind: CrateKind,
}

#[derive(Debug)]
pub(crate) struct Package {
    directory: Location,
    name: String,
    manifest: Arc<Location>,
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
            [Part::Named(_file)] => inside.name(Naming::Extension) == Some(OsStr::new(Workspace::SOURCE_EXTENSION)),
            [_, Part::Named(main)] => *main == Workspace::MAIN,
            _ => false,
        };
        rooted.then(|| Target { path: path.clone(), kind })
    }
}

impl Package {
    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn claim(&self) -> Option<&str> {
        self.claims.first().map(String::as_str)
    }

    pub(crate) fn binaries(&self) -> &[String] {
        &self.binaries
    }

    pub(crate) fn parts(&self, real: &Location) -> Option<Vec<String>> {
        let inside = real.strip_prefix(&self.directory).ignoring(Ignored::Outside)?;
        Some(inside.components().map(|part| part.as_os_str().to_string_lossy().into_owned()).collect())
    }

    pub(crate) fn found(&self, headline: &'static str, found: impl IntoIterator<Item = Found>) -> Findings {
        Findings::found(headline, &self.manifest, found)
    }

    pub(crate) fn audited(&self) -> Findings {
        let tested = self.features.iter().filter_map(|feature| NoTestOnlyApi::feature(feature.line, &feature.name));
        let open = self.unopted.iter().map(|target| Found::at(target.line, &target.name, TargetOptouts::FIX));
        self.found(NoTestOnlyApi::HEADLINE, tested).joined(self.found(TargetOptouts::HEADLINE, open))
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
            .map(|file| Target { path: directory.join(file.spelled()), kind: CrateKind::from(*file) });
        let targets = Folder::VARIANTS
            .iter()
            .flat_map(|folder| tree.targets(&directory.join(folder.spelled()), CrateKind::from(*folder)));
        let all = package.declared.iter().cloned().chain(fixed).chain(targets);
        all.filter(|target| tree.text(&target.path).is_some())
            .map(|target| CrateRoot { target, package: Arc::clone(package) })
            .collect()
    }
}

impl Section {
    fn built(self, tree: &Tree, directory: &Location) -> Vec<Location> {
        let file = |relative: &str| tree.text(&directory.join(relative)).map(|_| directory.join(relative));
        match self {
            Section::Bin => {
                let nested = tree.targets(&directory.join(Folder::Bins.spelled()), CrateKind::Binary);
                file(Fixed::Binary.spelled()).into_iter().chain(nested.into_iter().map(|bin| bin.path)).collect()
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
