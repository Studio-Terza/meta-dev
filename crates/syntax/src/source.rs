use std::slice;
use std::sync::Arc;

use file_ports::{Location, Naming, Part};
use invariants::Ignoring;
use json_ports::Switch;
use pipeline::Measure;
use syn::ItemMod;

use crate::claims::{Claim, Claimed, Claims, Item, Kind, Place, Relation, Writing, Written};
use crate::finding::{Findings, Found, Line};
use crate::gate::Gate;
use crate::ignored::Ignored;
use crate::model::{Module, Reach, Rooting, Visibility};
use crate::named::Named;
use crate::workspace::{Charter, CrateKind, Folder, Package};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Seat {
    Root,
    Nested,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Standing {
    pub gate: Gate,
    pub reach: Reach,
}

#[derive(Clone, Debug)]
pub(crate) struct ModulePath {
    pub root: Item,
    pub own: Item,
    pub standing: Standing,
}

#[derive(Debug)]
pub(crate) struct Source {
    file: Named,
    real: Arc<Location>,
    shown: Arc<Location>,
    text: String,
    package: Arc<Package>,
    kind: CrateKind,
    module: ModulePath,
    reached: CrateKind,
}

#[derive(Debug)]
pub(crate) struct Opened<'file> {
    source: &'file Source,
    open: Vec<Item>,
}

impl Standing {
    pub(crate) const OPEN: Standing = Standing { gate: Gate::Entered, reach: Reach::Exported };

    pub(crate) fn and(self, inner: Standing) -> Standing {
        Standing { gate: self.gate.and(inner.gate), reach: self.reach.and(inner.reach) }
    }
}

impl From<&ItemMod> for Standing {
    fn from(module: &ItemMod) -> Standing {
        Standing { gate: Gate::of(&module.attrs), reach: Visibility::of(&module.vis).reach() }
    }
}

impl ModulePath {
    pub(crate) fn child(&self, below: &[Named], standing: Standing) -> ModulePath {
        ModulePath { root: self.root.clone(), own: self.own.below(Kind::Module, below), standing }
    }

    pub(crate) fn rooted(package: &Package, shown: &Location) -> ModulePath {
        let spelled = Named::from(shown.display().to_string().as_str());
        let root = package.krate.below(Kind::Module, &[spelled]);
        ModulePath { own: root.clone(), root, standing: Standing::OPEN }
    }
}

impl Source {
    const MAIN: &'static str = "main.rs";
    const SOURCE: &'static str = "src";

    pub(crate) fn new(
        package: Arc<Package>,
        real: Arc<Location>,
        shown: Arc<Location>,
        module: ModulePath,
        reached: CrateKind,
        text: String,
    ) -> Source {
        let kind = Source::situated(&package, &real).unwrap_or(reached);
        let file = Named::from(shown.display().to_string().as_str());
        Source { file, real, shown, text, package, kind, module, reached }
    }

    fn situated(package: &Package, real: &Location) -> Option<CrateKind> {
        let inside = package.inside(real)?;
        let first = inside.components().next().map(Part::spelled)?;
        let folder = || first.parse::<Folder>().ignoring(Ignored::Unfiled).map(CrateKind::from);
        (first == Source::SOURCE).then_some(CrateKind::Library).or_else(folder)
    }

    pub(crate) fn opened(&self) -> Opened<'_> {
        Opened { source: self, open: Vec::new() }
    }

    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    pub(crate) fn inside(&self) -> Option<Location> {
        self.package.inside(&self.real)
    }

    pub(crate) fn item(&self, kind: Kind, path: &[Named]) -> Item {
        self.package.krate.below(kind, path)
    }

    pub(crate) fn states(&self, relation: Relation, object: Item, line: Line) -> Claim {
        Claim::new(self.item(Kind::File, slice::from_ref(&self.file)), relation, object, line)
    }

    pub(crate) fn builds(&self) -> impl Iterator<Item = Claim> {
        let over = self.package.built_over();
        over.map(|built| Claim::new(self.package.krate.clone(), Relation::Builds, built, Line::default()))
    }

    pub(crate) fn claimed(&self, claims: Claims) -> Claimed {
        let placed = self.package.krate.marking(self.place().mark());
        let situated = [placed].into_iter().chain(self.compiled());
        let situation = situated.map(|item| self.states(Relation::Situates, item, Line::default()));
        Claimed::at(&self.shown, claims.joined(Claims::of(situation)))
    }

    pub(crate) fn flagged(&self, headline: &'static str, found: impl IntoIterator<Item = Found>) -> Findings {
        Findings::from_iter(found.into_iter().map(|each| each.in_file(headline, &self.shown)))
    }

    pub(crate) fn place(&self) -> Place {
        match self.kind {
            CrateKind::Library | CrateKind::Binary | CrateKind::Build => Place::Shipped,
            CrateKind::Tests => Place::Tests,
            CrateKind::Examples | CrateKind::Benches => Place::Elsewhere,
        }
    }

    pub(crate) fn seat(&self) -> Seat {
        if self.module.own == self.module.root { Seat::Root } else { Seat::Nested }
    }

    pub(crate) fn program_root(&self) -> Option<&Location> {
        let started = match self.reached {
            CrateKind::Binary => self.real.name(Naming::Whole)? == Source::MAIN,
            CrateKind::Library => self.seat() == Seat::Root && self.package.proc_macro == Switch::On,
            CrateKind::Build | CrateKind::Tests | CrateKind::Examples | CrateKind::Benches => false,
        };
        started.then_some(&*self.real)
    }

    pub(crate) fn compiled(&self) -> Option<Item> {
        (self.place() == Place::Shipped && self.reached != CrateKind::Binary).then(|| self.package.krate.clone())
    }

    pub(crate) fn charter(&self) -> Charter {
        self.package.charter()
    }
}

impl Opened<'_> {
    fn module(&self) -> &Item {
        self.open.last().unwrap_or(&self.source.module.own)
    }

    pub(crate) fn standing(&self) -> Standing {
        self.source.module.standing
    }

    pub(crate) fn entered(&mut self, module: Module<'_>) -> Option<Item> {
        let name = module.items().map(|_inline| module.name().text());
        let below = self.item(Kind::Module, name.as_slice());
        self.open.joining(vec![below.clone()]);
        name.map(|_inline| below)
    }

    pub(crate) fn left(&mut self) {
        self.open.pop();
    }

    pub(crate) fn item(&self, kind: Kind, below: &[Named]) -> Item {
        self.module().below(kind, below)
    }

    pub(crate) fn reached(&self, kind: Kind, written: &Written) -> Item {
        match written.writing {
            Writing::Rooted => self.source.module.root.below(kind, &written.names),
            Writing::Below | Writing::Global => self.item(kind, &written.names),
        }
    }

    pub(crate) fn spelling(&self, rooting: Rooting, segments: &[Named]) -> Option<Written> {
        Written::spelling(rooting, segments, &self.module().inside())
    }
}
