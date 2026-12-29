use std::sync::Arc;

use file_ports::{Location, Naming};
use invariants::Ignoring;

use crate::finding::{Findings, Found};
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
}

#[derive(Debug)]
struct Situated {
    kind: CrateKind,
}

#[derive(Clone, Debug)]
pub(crate) struct ModulePath {
    names: Vec<String>,
    gate: Gate,
}

#[derive(Debug)]
pub(crate) struct Source {
    real: Arc<Location>,
    shown: Arc<Location>,
    text: String,
    package: Arc<Package>,
    situated: Situated,
    module: ModulePath,
}

impl Situated {
    const SOURCE: &'static str = "src";

    fn of(package: &Package, real: &Location, fallback: CrateKind) -> Situated {
        let parts = package.parts(real).unwrap_or_default();
        let target = parts.first().and_then(|first| first.parse::<Folder>().ignoring(Ignored::Unfiled));
        match (parts.first(), target) {
            (Some(source), _) if source == Situated::SOURCE => Situated { kind: CrateKind::Library },
            (_, Some(folder)) => Situated { kind: CrateKind::from(folder) },
            _ => Situated { kind: fallback },
        }
    }

    fn place(&self) -> Place {
        match self.kind {
            CrateKind::Library | CrateKind::Binary | CrateKind::Build => Place::Shipped,
            CrateKind::Tests => Place::Tests,
            CrateKind::Examples | CrateKind::Benches => Place::Elsewhere,
        }
    }
}

impl ModulePath {
    pub(crate) fn root() -> ModulePath {
        ModulePath { names: Vec::new(), gate: Gate::Entered }
    }

    pub(crate) fn child(&self, below: impl IntoIterator<Item = String>, gate: Gate) -> ModulePath {
        ModulePath { names: self.names.iter().cloned().chain(below).collect(), gate: self.gate.and(gate) }
    }
}

impl Source {
    const MODULE_FILE: &'static str = "mod.rs";

    pub(crate) fn new(
        package: Arc<Package>,
        real: Arc<Location>,
        shown: Arc<Location>,
        module: ModulePath,
        reached: CrateKind,
        text: String,
    ) -> Source {
        let situated = Situated::of(&package, &real, reached);
        Source { real, shown, text, package, situated, module }
    }

    pub(crate) fn findings(&self, headline: &'static str, found: impl IntoIterator<Item = Found>) -> Findings {
        Findings::found(headline, &self.shown, found)
    }

    pub(crate) fn gate(&self) -> Gate {
        self.module.gate
    }

    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    pub(crate) fn packaged(&self) -> &str {
        self.package.name()
    }

    pub(crate) fn binaries(&self) -> &[String] {
        self.package.binaries()
    }

    pub(crate) fn claim(&self) -> Option<&str> {
        self.package.claim()
    }

    pub(crate) fn place(&self) -> Place {
        self.situated.place()
    }

    pub(crate) fn landing(&self, reached: &Location) -> Place {
        let landed = self.real.parent().unwrap_or_default().join(reached).normalized();
        Situated::of(&self.package, &landed, self.situated.kind).place()
    }

    pub(crate) fn depth(&self) -> usize {
        self.package.parts(&self.real).map_or(0, |parts| parts.len().saturating_sub(1))
    }

    pub(crate) fn nested(&self) -> usize {
        let module_file = self.real.name(Naming::Whole).filter(|name| *name == Source::MODULE_FILE);
        match (module_file, self.module.names.first()) {
            (Some(_), _) | (None, None) => 0,
            (None, Some(_)) => 1,
        }
    }

    pub(crate) fn ported(&self) -> Option<Ported> {
        self.claim().filter(|_claimed| self.place() == Place::Shipped).map(|_claimed| Ported::Package)
    }
}
