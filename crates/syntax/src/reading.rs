use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::io;
use std::sync::{Arc, Mutex};
use std::{iter, mem};

use file_ports::{FileFailure, Location, Naming};
use invariants::Unpoisoned;
use pipeline::{Frontier, Measure, Stepping, Walk, Walked};
use rayon::iter::{IntoParallelIterator, ParallelIterator};
use syn::Item;

use crate::failure::Failure;
use crate::gate::Gate;
use crate::model::{Reach, Visibility};
use crate::source::{ModulePath, Source};
use crate::spent::{Spent, Stage};
use crate::tree::Tree;
use crate::walk::{Facts, Walker};
use crate::workspace::{CrateKind, CrateRoot, Package};

pipeline::measured! {
    #[derive(Debug)]
    pub struct Read {
        pub failures: Vec<Failure>,
        pub facts: Facts,
        pub spent: Spent,
    }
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
    name: String,
    inline: Vec<String>,
    path: Option<String>,
    gate: Gate,
    reach: Reach,
}

#[derive(Debug)]
struct Nested(Location);

impl Stepping for Nested {
    type Item = Named;

    fn stepped(self, name: Named) -> Nested {
        Nested(self.0.join(name.0))
    }
}

#[derive(Debug)]
struct Named(String);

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
    fn modules(&self) -> impl Iterator<Item = &'items syn::ItemMod> + use<'items> {
        self.items.iter().filter_map(|item| match item {
            Item::Mod(module) => Some(module),
            _ => None,
        })
    }

    fn inline(&self) -> Vec<Nest<'items>> {
        self.modules()
            .filter_map(|module| {
                let (_, inner) = module.content.as_ref()?;
                let within = self.within.iter().cloned().chain([module.ident.to_string()]).collect();
                let gate = self.gate.and(Gate::of(&module.attrs));
                Some(Nest { items: inner, within, gate, reach: self.reach.and(Visibility::of(&module.vis).reach()) })
            })
            .collect()
    }

    fn declared(&self) -> Vec<Declared> {
        self.modules()
            .filter(|module| module.content.is_none())
            .map(|module| Declared {
                name: module.ident.to_string(),
                inline: self.within.clone(),
                path: Tree::path_attribute(&module.attrs),
                gate: self.gate.and(Gate::of(&module.attrs)),
                reach: self.reach.and(Visibility::of(&module.vis).reach()),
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
    within: Vec<String>,
    gate: Gate,
    reach: Reach,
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
            .map(|root| Module {
                real: Arc::new(root.path().clone()),
                path: ModulePath::root(Arc::new(root.path().clone())),
                package: Arc::clone(root.package()),
                kind: root.kind(),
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
        let parsed = spent.timed(Stage::Parse, || syn::parse_file(&text));
        match parsed {
            Ok(file) => {
                let declared = Reader::declared(&file.items, &[], module.path.gate(), module.path.reach());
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
                let walked = spent.timed(Stage::Visit, || Walker::walked(&source, &file));
                let facts = spent.timed(Stage::Claim, || walked.facts(&source));
                Parsed { read: Read { failures: Vec::new(), facts, spent }, children }
            }
            Err(source) => Parsed {
                read: Read::failed(Failure::Parse {
                    path: Location::clone(&shown),
                    line: source.span().start().line,
                    source,
                }),
                children: Vec::new(),
            },
        }
    }

    fn declared(items: &[Item], inline: &[String], gate: Gate, reach: Reach) -> Vec<Declared> {
        let first = Nest { items, within: inline.to_vec(), gate, reach };
        let levels = iter::successors(Some(vec![first]), |level| {
            let deeper: Vec<Nest<'_>> = level.iter().flat_map(Nest::inline).collect();
            match deeper.as_slice() {
                [] => None,
                [_, ..] => Some(deeper),
            }
        });
        levels.flatten().flat_map(|scope| scope.declared()).collect()
    }

    fn child(&self, parent: &Module, declared: &Declared) -> Result<Module, Failure> {
        let real = &parent.real;
        let directory = real.parent().unwrap_or_default();
        let own = match parent.nesting {
            Nesting::Beside => directory.clone(),
            Nesting::Below => directory.join(real.name(Naming::Stem).unwrap_or_default()),
        };
        let nested = Walk::stepped(Nested(own), declared.inline.iter().cloned().map(Named)).0;
        let candidates: Vec<Location> = match &declared.path {
            Some(path) if declared.inline.is_empty() => vec![directory.join(path)],
            Some(path) => vec![nested.join(path)],
            None => vec![
                nested.join(format!("{}.rs", declared.name)),
                nested.join(&declared.name).join(Reader::MODULE_FILE),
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
        Ok(Module {
            real: Arc::new(chosen),
            path: parent.path.child(
                declared.inline.iter().cloned().chain([declared.name.clone()]),
                declared.gate,
                declared.reach,
            ),
            package: Arc::clone(&parent.package),
            kind: parent.kind,
            nesting,
        })
    }
}
