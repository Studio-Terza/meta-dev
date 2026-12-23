use std::collections::BTreeSet;
use std::io;
use std::sync::{Arc, Mutex};

use file_ports::{FileFailure, Location, Naming, Renaming, Text};
use invariants::Unpoisoned;
use pipeline::{Frontier, Measure, Stepping, Walk, Walked};
use rayon::iter::{IntoParallelIterator, ParallelIterator};

use crate::failure::Failure;
use crate::heard::{Declared, Filing, Heard, ModulePath};
use crate::named::Named;
use crate::parsed::Parsed;
use crate::spent::{Spent, Stage};
use crate::tree::{Filed, Tree};
use crate::workspace::{CrateKind, CrateRoot, Package};

#[derive(newtype_derive::Measure, Debug, Default)]
pub(crate) struct Read {
    pub failures: Vec<Failure>,
    pub heard: Vec<Heard>,
    pub spent: Spent,
}

#[derive(Debug)]
struct Module {
    real: Arc<Location>,
    path: ModulePath,
    package: Arc<Package>,
    kind: CrateKind,
    nesting: Nesting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Nesting {
    Beside,
    Below,
}

#[derive(Debug)]
struct Nested(Location);

impl Stepping for Nested {
    type Item = Named;

    fn stepped(self, name: Named) -> Nested {
        Nested(self.0.join(&name))
    }
}

#[derive(Debug)]
struct Round<'reader, 'run> {
    reader: &'reader Reader<'run>,
    pending: Vec<Result<Module, Failure>>,
    reads: Vec<Read>,
}

#[derive(Debug, Default)]
struct Opened {
    read: Read,
    children: Vec<Result<Module, Failure>>,
}

impl<'reader, 'run> Frontier for Round<'reader, 'run> {
    type Reached = Vec<Read>;

    fn stepped(self) -> Walked<Round<'reader, 'run>, Vec<Read>> {
        let Round { reader, pending, reads } = self;
        match pending.first() {
            None => Walked::Reached(reads),
            Some(_first) => {
                let opened: Vec<Opened> = pending.into_par_iter().map(|child| reader.opened(child)).collect();
                let (found, children): (Vec<Read>, Vec<Vec<Result<Module, Failure>>>) =
                    opened.into_iter().map(|each| (each.read, each.children)).unzip();
                let all = reads.into_iter().chain(found).collect();
                Walked::Going(Round { reader, pending: children.into_iter().flatten().collect(), reads: all })
            }
        }
    }
}

#[derive(Debug)]
pub(crate) struct Reader<'run> {
    tree: &'run Tree,
    seen: Mutex<BTreeSet<Arc<Location>>>,
}

impl From<Failure> for Opened {
    fn from(failure: Failure) -> Opened {
        Opened { read: Read { failures: vec![failure], ..Read::default() }, children: Vec::new() }
    }
}

impl<'run> Reader<'run> {
    pub(crate) fn new(tree: &'run Tree) -> Reader<'run> {
        Reader { tree, seen: Mutex::default() }
    }

    pub(crate) fn read(&self, roots: Vec<CrateRoot>) -> Read {
        let (libraries, rest): (Vec<Module>, Vec<Module>) = roots
            .into_iter()
            .map(|CrateRoot { target, package }| Module {
                path: ModulePath::rooted(&package, &self.tree.shown(&target.path)),
                real: Arc::new(target.path),
                package,
                kind: target.kind,
                nesting: Nesting::Beside,
            })
            .partition(|module| module.kind == CrateKind::Library);
        let (binaries, others): (Vec<Module>, Vec<Module>) =
            rest.into_iter().partition(|module| module.kind == CrateKind::Binary);
        let read = [libraries, others, binaries].into_iter().flat_map(|phase| {
            let pending = phase.into_iter().map(Ok).collect();
            Walk::walked(Round { reader: self, pending, reads: Vec::new() })
        });
        let mut every = Read::total(read.collect::<Vec<Read>>());
        every.heard.sort_by(|one, two| one.filing.path.cmp(&two.filing.path));
        every
    }

    fn opened(&self, child: Result<Module, Failure>) -> Opened {
        match child {
            Ok(module) => {
                let mut seen = self.seen.lock().unpoisoned();
                let earlier = seen.contains(&module.real);
                seen.joining(BTreeSet::from([Arc::clone(&module.real)]));
                drop(seen);
                if earlier { Opened::default() } else { self.parsed(&module) }
            }
            Err(failure) => Opened::from(failure),
        }
    }

    fn parsed(&self, module: &Module) -> Opened {
        let shown = self.tree.shown(&module.real);
        let text = self.tree.text(&module.real).cloned().unwrap_or_default();
        let mut spent = Spent::default();
        match spent.timed(Stage::Parse, || text.as_ref().parse::<Parsed>()) {
            Ok(file) => {
                let heard = spent.timed(Stage::Visit, || {
                    let path = module.path.clone();
                    let filing = Filing::new(&module.package, &module.real, shown, path, module.kind, &text);
                    Heard::of(filing, &text, &file)
                });
                let children = heard.declared.iter().map(|declared| self.child(module, declared)).collect();
                Opened { read: Read { failures: Vec::new(), heard: vec![heard], spent }, children }
            }
            Err(source) => Opened::from(Failure::Parse { path: Location::clone(&shown), source }),
        }
    }

    fn child(&self, parent: &Module, declared: &Declared) -> Result<Module, Failure> {
        let real = &parent.real;
        let directory = real.parent().unwrap_or_default();
        let own = match parent.nesting {
            Nesting::Beside => directory,
            Nesting::Below => directory.join(real.name(Naming::Stem).unwrap_or_default()),
        };
        let nested = Walk::stepped(Nested(own), declared.inline.iter().cloned()).0;
        let inside = nested.join(&declared.name);
        let rust = Renaming::AddedExtension(Text::told(&Location::from(Filed::Rust)));
        let candidates = [inside.renamed(&rust), inside.join(Filed::Module)];
        let chosen = candidates
            .iter()
            .map(Location::normalized)
            .find(|resolved| self.tree.text(resolved).is_some())
            .ok_or_else(|| Failure::Read {
                path: candidates.first().map_or_default(|first| Location::clone(&self.tree.shown(first))),
                source: FileFailure::from(io::ErrorKind::NotFound),
            })?;
        let whole = chosen.name(Naming::Whole);
        let nesting = if whole == Some(Location::from(Filed::Module)) { Nesting::Beside } else { Nesting::Below };
        Ok(Module {
            real: Arc::new(chosen),
            path: declared.path.clone(),
            package: Arc::clone(&parent.package),
            kind: parent.kind,
            nesting,
        })
    }
}
