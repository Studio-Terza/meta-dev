use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::io;
use std::sync::{Arc, Mutex};
use std::{iter, mem};

use file_ports::{FileFailure, Location, Naming};
use invariants::Unpoisoned;
use pipeline::{Frontier, Measure, Stepping, Walk, Walked};
use rayon::iter::{IntoParallelIterator, ParallelIterator};
use syn::{Item, ItemMod, parse_file};

use crate::failure::Failure;
use crate::finding::Line;
use crate::named::Named;
use crate::source::{ModulePath, Source, Standing};
use crate::spent::{Spent, Stage};
use crate::tree::Tree;
use crate::walk::{Facts, Walker};
use crate::workspace::{CrateKind, CrateRoot, Package};

#[derive(newtype_derive::Measure, Debug, Default)]
pub struct Read {
    pub failures: Vec<Failure>,
    pub facts: Facts,
    pub spent: Spent,
}

impl Read {
    fn failed(failure: Failure) -> Read {
        Read { failures: vec![failure], ..Read::default() }
    }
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
struct Declared {
    name: Named,
    inline: Vec<Named>,
    path: Option<String>,
    standing: Standing,
}

#[derive(Debug)]
struct Nested(Location);

impl Stepping for Nested {
    type Item = Named;

    fn stepped(self, name: Named) -> Nested {
        Nested(self.0.join(name.read()))
    }
}

#[derive(Debug, Default)]
struct Parsed {
    read: Read,
    children: Vec<Result<Module, Failure>>,
}

#[derive(Debug)]
struct Round<'reader, 'run> {
    reader: &'reader Reader<'run>,
    pending: Vec<Result<Module, Failure>>,
    reads: Vec<Read>,
}

impl<'items> Nest<'items> {
    fn modules(&self) -> impl Iterator<Item = &'items ItemMod> + use<'items> {
        self.items.iter().filter_map(|item| match item {
            Item::Mod(module) => Some(module),
            _ => None,
        })
    }

    fn inline(&self) -> Vec<Nest<'items>> {
        self.modules()
            .filter_map(|module| {
                let (_, inner) = module.content.as_ref()?;
                let within = self.within.iter().cloned().chain([Named::from(&module.ident)]).collect();
                Some(Nest { items: inner, within, standing: self.standing.and(Standing::from(module)) })
            })
            .collect()
    }

    fn below(self) -> Vec<Declared> {
        let levels = iter::successors(Some(vec![self]), |level| {
            let deeper: Vec<Nest<'_>> = level.iter().flat_map(Nest::inline).collect();
            match deeper.as_slice() {
                [] => None,
                [_, ..] => Some(deeper),
            }
        });
        levels.flatten().flat_map(|scope| scope.declared()).collect()
    }

    fn declared(&self) -> Vec<Declared> {
        self.modules()
            .filter(|module| module.content.is_none())
            .map(|module| Declared {
                name: Named::from(&module.ident),
                inline: self.within.clone(),
                path: Tree::path_attribute(&module.attrs),
                standing: self.standing.and(Standing::from(module)),
            })
            .collect()
    }
}

impl<'reader, 'run> Frontier for Round<'reader, 'run> {
    type Reached = Vec<Read>;

    fn stepped(self) -> Walked<Round<'reader, 'run>, Vec<Read>> {
        let Round { reader, pending, reads } = self;
        match pending.first() {
            None => Walked::Reached(reads),
            Some(_first) => {
                let parsed: Vec<Parsed> = pending.into_par_iter().map(|child| reader.visited(child)).collect();
                let (found, children): (Vec<Read>, Vec<Vec<Result<Module, Failure>>>) =
                    parsed.into_iter().map(|each| (each.read, each.children)).unzip();
                let all = reads.into_iter().chain(found).collect();
                Walked::Going(Round { reader, pending: children.into_iter().flatten().collect(), reads: all })
            }
        }
    }
}

#[derive(Debug)]
struct Nest<'items> {
    items: &'items [Item],
    within: Vec<Named>,
    standing: Standing,
}

#[derive(Debug)]
pub(crate) struct Reader<'run> {
    tree: &'run Tree,
    seen: Mutex<BTreeSet<Arc<Location>>>,
}

impl<'run> Reader<'run> {
    const MODULE_FILE: &'static str = "mod.rs";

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
        let files: Vec<Read> = [libraries, others, binaries]
            .into_iter()
            .flat_map(|phase| self.walked(phase.into_iter().map(Ok).collect()))
            .collect();
        let mut spent = Spent::default();
        let read = spent.timed(Stage::Gather, || Read::total(files));
        Read { spent: read.spent.joined(spent), ..read }
    }

    fn walked(&self, first: Vec<Result<Module, Failure>>) -> Vec<Read> {
        Walk::walked(Round { reader: self, pending: first, reads: Vec::new() })
    }

    fn visited(&self, child: Result<Module, Failure>) -> Parsed {
        match child {
            Ok(found) => {
                let mut seen = self.seen.lock().unpoisoned();
                let fresh = !seen.contains(&found.real);
                *seen = mem::take(&mut *seen).into_iter().chain([Arc::clone(&found.real)]).collect();
                drop(seen);
                if fresh { self.parsed(&found) } else { Parsed::default() }
            }
            Err(failure) => Parsed { read: Read::failed(failure), children: Vec::new() },
        }
    }

    fn parsed(&self, module: &Module) -> Parsed {
        let shown = self.tree.shown(&module.real);
        let text = self.tree.text(&module.real).unwrap_or_default().to_owned();
        let mut spent = Spent::default();
        let parsed = spent.timed(Stage::Parse, || parse_file(&text));
        match parsed {
            Ok(file) => {
                let declared = Nest { items: &file.items, within: Vec::new(), standing: module.path.standing }.below();
                let children: Vec<Result<Module, Failure>> =
                    declared.iter().map(|declaration| self.child(module, declaration)).collect();
                let source = Source::new(
                    Arc::clone(&module.package),
                    Arc::clone(&module.real),
                    shown,
                    module.path.clone(),
                    module.kind,
                    text,
                );
                let facts = Walker::facts(&source, &file, &mut spent);
                Parsed { read: Read { failures: Vec::new(), facts, spent }, children }
            }
            Err(source) => Parsed {
                read: Read::failed(Failure::Parse {
                    path: Location::clone(&shown),
                    line: Line::from(source.span()),
                    source,
                }),
                children: Vec::new(),
            },
        }
    }

    fn child(&self, parent: &Module, declared: &Declared) -> Result<Module, Failure> {
        let real = &parent.real;
        let directory = real.parent().unwrap_or_default();
        let own = match parent.nesting {
            Nesting::Beside => directory.clone(),
            Nesting::Below => directory.join(real.name(Naming::Stem).unwrap_or_default()),
        };
        let nested = Walk::stepped(Nested(own), declared.inline.iter().cloned()).0;
        let candidates: Vec<Location> = match &declared.path {
            Some(path) if declared.inline.is_empty() => vec![directory.join(path)],
            Some(path) => vec![nested.join(path)],
            None => vec![
                nested.join(format!("{}.rs", declared.name)),
                nested.join(declared.name.read()).join(Reader::MODULE_FILE),
            ],
        };
        let chosen = candidates
            .iter()
            .map(Location::normalized)
            .find(|resolved| self.tree.text(resolved).is_some())
            .ok_or_else(|| Failure::Read {
                path: candidates.first().map_or_default(|first| Location::clone(&self.tree.shown(first))),
                source: FileFailure::Missing(io::Error::from(io::ErrorKind::NotFound)),
            })?;
        let nesting = if chosen.name(Naming::Whole) == Some(OsStr::new(Reader::MODULE_FILE)) {
            Nesting::Beside
        } else {
            Nesting::Below
        };
        let below: Vec<Named> = declared.inline.iter().chain([&declared.name]).cloned().collect();
        Ok(Module {
            real: Arc::new(chosen),
            path: parent.path.child(&below, declared.standing),
            package: Arc::clone(&parent.package),
            kind: parent.kind,
            nesting,
        })
    }
}
