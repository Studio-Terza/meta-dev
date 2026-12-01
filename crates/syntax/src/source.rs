use std::path::Path;
use std::sync::Arc;

use invariants::Ignoring;
use syn::Visibility;

use crate::gate::Gate;
use crate::ignored::Ignored;
use crate::workspace::{CrateKind, Folder, Package};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    Shipped,
    Tests,
    Elsewhere,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ported {
    Package,
    Module,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reach {
    Exported,
    Internal,
}

#[derive(Debug)]
struct Location {
    kind: CrateKind,
}

#[derive(Clone, Debug)]
pub(crate) struct ModulePath {
    root: Arc<Path>,
    names: Vec<String>,
    gate: Gate,
    reach: Reach,
}

#[derive(Debug)]
pub(crate) struct Source {
    real: Arc<Path>,
    shown: Arc<Path>,
    text: String,
    package: Arc<Package>,
    location: Location,
    module: ModulePath,
    reached: CrateKind,
}

impl Location {
    const SOURCE: &'static str = "src";

    fn of(package: &Package, real: &Path, fallback: CrateKind) -> Location {
        let inside = real.strip_prefix(package.directory()).ignoring(Ignored::Outside).unwrap_or(real);
        let parts: Vec<String> =
            inside.components().map(|component| component.as_os_str().to_string_lossy().into_owned()).collect();
        let target = parts.first().and_then(|first| first.parse::<Folder>().ignoring(Ignored::Unfiled));
        match (parts.first(), target) {
            (Some(source), _) if source == Location::SOURCE => Location { kind: CrateKind::Library },
            (_, Some(folder)) => Location { kind: CrateKind::from(folder) },
            _ => Location { kind: fallback },
        }
    }
}

impl Reach {
    pub(crate) fn of(visibility: &Visibility) -> Reach {
        match visibility {
            Visibility::Public(_) => Reach::Exported,
            Visibility::Restricted(_) | Visibility::Inherited => Reach::Internal,
        }
    }

    pub(crate) fn and(self, inner: Reach) -> Reach {
        match self {
            Reach::Exported => inner,
            Reach::Internal => Reach::Internal,
        }
    }

    pub(crate) fn exported(self) -> Option<Reach> {
        Some(self).filter(|reach| *reach == Reach::Exported)
    }
}

impl ModulePath {
    pub(crate) fn root(root: Arc<Path>) -> ModulePath {
        ModulePath { root, names: Vec::new(), gate: Gate::Entered, reach: Reach::Exported }
    }

    pub(crate) fn child(&self, below: impl IntoIterator<Item = String>, gate: Gate, reach: Reach) -> ModulePath {
        let names = self.names.iter().cloned().chain(below).collect();
        ModulePath { root: Arc::clone(&self.root), names, gate, reach }
    }

    pub(crate) fn reach(&self) -> Reach {
        self.reach
    }

    pub(crate) fn gate(&self) -> Gate {
        self.gate
    }

    pub(crate) fn crate_root(&self) -> &Arc<Path> {
        &self.root
    }

    pub(crate) fn names(&self) -> &[String] {
        &self.names
    }
}

impl Source {
    const PORTS: &'static str = "ports";
    const MAIN: &'static str = "main.rs";

    pub(crate) fn new(
        package: Arc<Package>,
        real: Arc<Path>,
        shown: Arc<Path>,
        module: ModulePath,
        reached: CrateKind,
        text: String,
    ) -> Source {
        let location = Location::of(&package, &real, reached);
        Source { real, shown, text, package, location, module, reached }
    }

    pub(crate) fn module(&self) -> &ModulePath {
        &self.module
    }

    pub(crate) fn gate(&self) -> Gate {
        self.module.gate
    }

    pub(crate) fn real(&self) -> &Path {
        &self.real
    }

    pub(crate) fn shown(&self) -> &Arc<Path> {
        &self.shown
    }

    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    pub(crate) fn package(&self) -> &Arc<Package> {
        &self.package
    }

    pub(crate) fn place(&self) -> Place {
        match self.location.kind {
            CrateKind::Library | CrateKind::Binary | CrateKind::Build => Place::Shipped,
            CrateKind::Tests => Place::Tests,
            CrateKind::Examples | CrateKind::Benches => Place::Elsewhere,
        }
    }

    pub(crate) fn binary_root(&self) -> Option<&Path> {
        let main = self.real.file_name().filter(|name| *name == Source::MAIN);
        main.filter(|_main| self.reached == CrateKind::Binary).map(|_main| &*self.real)
    }

    pub(crate) fn own_crate(&self) -> Option<String> {
        (self.place() == Place::Shipped && self.reached != CrateKind::Binary).then(|| self.package.crate_name())
    }

    pub(crate) fn exporting(&self) -> Option<String> {
        self.module.reach.exported().and_then(|_exported| self.own_crate())
    }

    pub(crate) fn ported(&self) -> Option<Ported> {
        let last_word = self
            .package
            .name()
            .chars()
            .rev()
            .skip_while(|letter| !letter.is_alphanumeric())
            .take_while(|letter| letter.is_alphanumeric())
            .flat_map(char::to_lowercase);
        let named = self.place() == Place::Shipped && last_word.eq(Source::PORTS.chars().rev());
        let module = self.module.names.iter().any(|segment| segment == Source::PORTS);
        named.then_some(Ported::Package).or_else(|| module.then_some(Ported::Module))
    }
}
