use std::sync::Arc;

use file_ports::{Location, Naming};
use invariants::Ignoring;

use crate::claims::{Item, Kind, Read};
use crate::gate::Gate;
use crate::ignored::Ignored;
use crate::model::Reach;
use crate::workspace::{Built, Charter, CrateKind, Folder, Package};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    Shipped,
    Tests,
    Elsewhere,
}

impl Place {
    pub(crate) fn read(self) -> Read {
        match self {
            Place::Shipped => Read::Shipped,
            Place::Tests => Read::Tests,
            Place::Elsewhere => Read::Elsewhere,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ported {
    Package,
}

#[derive(Debug)]
struct Situated {
    kind: CrateKind,
}

#[derive(Clone, Debug)]
pub(crate) struct ModulePath {
    root: Arc<Location>,
    names: Vec<String>,
    gate: Gate,
    reach: Reach,
}

#[derive(Debug)]
pub(crate) struct Source {
    real: Arc<Location>,
    shown: Arc<Location>,
    text: String,
    package: Arc<Package>,
    situated: Situated,
    module: ModulePath,
    reached: CrateKind,
}

impl Situated {
    const SOURCE: &'static str = "src";

    fn of(package: &Package, real: &Location, fallback: CrateKind) -> Situated {
        let inside = real.strip_prefix(package.directory()).ignoring(Ignored::Outside).unwrap_or_else(|| real.clone());
        let parts: Vec<String> =
            inside.components().map(|part| part.as_os_str().to_string_lossy().into_owned()).collect();
        let target = parts.first().and_then(|first| first.parse::<Folder>().ignoring(Ignored::Unfiled));
        match (parts.first(), target) {
            (Some(source), _) if source == Situated::SOURCE => Situated { kind: CrateKind::Library },
            (_, Some(folder)) => Situated { kind: CrateKind::from(folder) },
            _ => Situated { kind: fallback },
        }
    }
}

impl ModulePath {
    pub(crate) fn root(root: Arc<Location>) -> ModulePath {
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

    pub(crate) fn rooted(&self, kind: Kind, krate: &str, within: &[String]) -> Item {
        Item::rooted(kind, krate, &self.root, within)
    }

    pub(crate) fn names(&self) -> &[String] {
        &self.names
    }
}

impl Source {
    const MAIN: &'static str = "main.rs";

    pub(crate) fn new(
        package: Arc<Package>,
        real: Arc<Location>,
        shown: Arc<Location>,
        module: ModulePath,
        reached: CrateKind,
        text: String,
    ) -> Source {
        let situated = Situated::of(&package, &real, reached);
        Source { real, shown, text, package, situated, module, reached }
    }

    pub(crate) fn module(&self) -> &ModulePath {
        &self.module
    }

    pub(crate) fn gate(&self) -> Gate {
        self.module.gate
    }

    pub(crate) fn real(&self) -> &Location {
        &self.real
    }

    pub(crate) fn shown(&self) -> &Arc<Location> {
        &self.shown
    }

    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    pub(crate) fn package(&self) -> &Arc<Package> {
        &self.package
    }

    pub(crate) fn place(&self) -> Place {
        match self.situated.kind {
            CrateKind::Library | CrateKind::Binary | CrateKind::Build => Place::Shipped,
            CrateKind::Tests => Place::Tests,
            CrateKind::Examples | CrateKind::Benches => Place::Elsewhere,
        }
    }

    pub(crate) fn program_root(&self) -> Option<&Location> {
        let main = self.real.name(Naming::Whole).filter(|name| *name == Source::MAIN);
        let binary = main.filter(|_main| self.reached == CrateKind::Binary).map(|_main| &*self.real);
        let root = self.module.names.is_empty().then_some(&*self.real);
        let expander =
            root.filter(|_root| self.reached == CrateKind::Library && self.package.built() == Built::ProcMacro);
        binary.or(expander)
    }

    pub(crate) fn own_crate(&self) -> Option<String> {
        (self.place() == Place::Shipped && self.reached != CrateKind::Binary).then(|| self.package.crate_name())
    }

    pub(crate) fn ported(&self) -> Option<Ported> {
        let chartered = self.package.charter() == Charter::Port;
        (self.place() == Place::Shipped && chartered).then_some(Ported::Package)
    }
}
