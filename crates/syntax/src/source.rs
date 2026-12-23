use std::sync::Arc;

use file_ports::{Location, Naming, Part};
use invariants::Ignoring;
use pipeline::Measure;
use syn::ItemMod;

use crate::claims::{Claim, Claimed, Claims, Item, Kind, Place, Relation, Writing, Written};
use crate::finding::{Findings, Found, Line};
use crate::gate::Gate;
use crate::ignored::Ignored;
use crate::model::{Module, Reach, Rooting, Visibility};
use crate::workspace::{Charter, CrateKind, Folder, Package};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Standing {
    pub gate: Gate,
    pub reach: Reach,
}

#[derive(Clone, Debug)]
pub(crate) struct ModulePath {
    pub root: Arc<Location>,
    pub names: Vec<String>,
    pub standing: Standing,
}

#[derive(Debug)]
pub(crate) struct Source {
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
    open: Vec<Vec<String>>,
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
    pub(crate) fn child(&self, below: impl IntoIterator<Item = String>, standing: Standing) -> ModulePath {
        let names = self.names.iter().cloned().chain(below).collect();
        ModulePath { root: Arc::clone(&self.root), names, standing }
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
        Source { real, shown, text, package, kind, module, reached }
    }

    fn situated(package: &Package, real: &Location) -> Option<CrateKind> {
        let inside = package.inside(real)?;
        let first = inside.components().next().map(Part::spelled)?;
        let folder = || first.parse::<Folder>().ignoring(Ignored::Unfiled).map(CrateKind::from);
        (first == Source::SOURCE).then_some(CrateKind::Library).or_else(folder)
    }

    pub(crate) fn opened(&self) -> Opened<'_> {
        Opened { source: self, open: vec![self.module.names.clone()] }
    }

    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    pub(crate) fn inside(&self) -> Option<Location> {
        self.package.inside(&self.real)
    }

    pub(crate) fn item(&self, kind: Kind, path: &[String]) -> Item {
        self.package.krate().below(kind, path)
    }

    pub(crate) fn states(&self, relation: Relation, object: Item, line: Line) -> Claim {
        let file = self.item(Kind::File, &[self.shown.display().to_string()]);
        Claim::new(file, relation, object, line)
    }

    pub(crate) fn builds(&self) -> impl Iterator<Item = Claim> {
        let over = self.package.built_over();
        over.map(|built| Claim::new(self.package.krate(), Relation::Builds, built, Line::default()))
    }

    pub(crate) fn claimed(&self, claims: Claims) -> Claimed {
        let placed = self.package.krate().marking(self.place().mark());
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

    pub(crate) fn crate_root(&self) -> Option<&Source> {
        self.module.names.is_empty().then_some(self)
    }

    pub(crate) fn program_root(&self) -> Option<&Location> {
        let main = self.real.name(Naming::Whole).filter(|name| *name == Source::MAIN);
        let binary = main.filter(|_main| self.reached == CrateKind::Binary).map(|_main| &*self.real);
        let library = self.crate_root().filter(|root| root.reached == CrateKind::Library);
        binary.or(library.filter(|root| root.package.expander().is_some()).map(|root| &*root.real))
    }

    pub(crate) fn compiled(&self) -> Option<Item> {
        (self.place() == Place::Shipped && self.reached != CrateKind::Binary).then(|| self.package.krate())
    }

    pub(crate) fn charter(&self) -> Charter {
        self.package.charter()
    }
}

impl Opened<'_> {
    fn within<'held>(&'held self, below: &'held [String]) -> impl Iterator<Item = String> {
        self.open.last().into_iter().flatten().chain(below).cloned()
    }

    fn rooted(&self, kind: Kind, names: impl Iterator<Item = String>) -> Item {
        let root = self.source.module.root.display().to_string();
        self.source.item(kind, &[root].into_iter().chain(names).collect::<Vec<String>>())
    }

    pub(crate) fn standing(&self) -> Standing {
        self.source.module.standing
    }

    pub(crate) fn entered(&mut self, module: Module<'_>) -> Option<Item> {
        let name = module.items().map(|_inline| module.name().text());
        let below = self.within(name.as_slice()).collect();
        self.open.joining(vec![below]);
        name.map(|_inline| self.item(Kind::Module, &[]))
    }

    pub(crate) fn left(&mut self) {
        self.open.pop();
    }

    pub(crate) fn item(&self, kind: Kind, below: &[String]) -> Item {
        self.rooted(kind, self.within(below))
    }

    pub(crate) fn reached(&self, kind: Kind, written: &Written) -> Item {
        match written.writing {
            Writing::Rooted => self.rooted(kind, written.names.iter().cloned()),
            Writing::Below | Writing::Global => self.item(kind, &written.names),
        }
    }

    pub(crate) fn spelling(&self, rooting: Rooting, segments: &[String]) -> Option<Written> {
        Written::spelling(rooting, segments, &self.within(&[]).collect::<Vec<String>>())
    }
}
