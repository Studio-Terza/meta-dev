use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::io;
use std::iter;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use file_ports::FileFailure;
use invariants::Unpoisoned;
use pipeline::Measure;
use rayon::iter::{IntoParallelIterator, ParallelIterator};
use syn::Item;

use crate::failure::Failure;
use crate::gate::Gate;
use crate::source::{ModulePath, Reach, Source};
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
    real: Arc<Path>,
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

#[derive(Debug, Default)]
struct Parsed {
    read: Read,
    children: Vec<Result<Module, Failure>>,
}

#[derive(Debug)]
struct Round {
    pending: Vec<Result<Module, Failure>>,
    read: Read,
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
    seen: Mutex<BTreeSet<Arc<Path>>>,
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
                real: Arc::from(root.path()),
                path: ModulePath::root(Arc::from(root.path())),
                package: Arc::clone(root.package()),
                kind: root.kind(),
                nesting: Nesting::Beside,
            })
            .partition(|module| module.kind == CrateKind::Library);
        let (binaries, others): (Vec<Module>, Vec<Module>) =
            rest.into_iter().partition(|module| module.kind == CrateKind::Binary);
        [libraries, others, binaries]
            .into_iter()
            .map(|phase| self.walked(phase.into_iter().map(Ok).collect()))
            .fold(Read::default(), Read::joined)
    }

    fn walked(&self, first: Vec<Result<Module, Failure>>) -> Read {
        let rounds = iter::repeat(()).try_fold(Round { pending: first, read: Read::default() }, |round, ()| {
            let Round { pending, read } = round;
            match pending.first() {
                None => ControlFlow::Break(read),
                Some(_first) => {
                    let parsed: Vec<Parsed> = pending.into_par_iter().map(|child| self.visited(child)).collect();
                    let (reads, children): (Vec<Read>, Vec<Vec<Result<Module, Failure>>>) =
                        parsed.into_iter().map(|each| (each.read, each.children)).unzip();
                    let joined = reads.into_iter().fold(read, Read::joined);
                    ControlFlow::Continue(Round { pending: children.into_iter().flatten().collect(), read: joined })
                }
            }
        });
        match rounds {
            ControlFlow::Break(read) | ControlFlow::Continue(Round { read, .. }) => read,
        }
    }

    fn visited(&self, child: Result<Module, Failure>) -> Parsed {
        match child {
            Ok(found) => {
                let fresh = self.seen.lock().unpoisoned().insert(Arc::clone(&found.real));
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
                let facts = spent.timed(Stage::Visit, || Walker::walked(&source, &file));
                Parsed { read: Read { failures: Vec::new(), facts, spent }, children }
            }
            Err(source) => Parsed {
                read: Read::failed(Failure::Parse {
                    path: shown.to_path_buf(),
                    line: source.span().start().line,
                    source,
                }),
                children: Vec::new(),
            },
        }
    }

    fn declared(items: &[Item], inline: &[String], gate: Gate, reach: Reach) -> Vec<Declared> {
        let first = Nest { items, within: inline.to_vec(), gate, reach };
        let walked = iter::repeat(()).try_fold((vec![first], Vec::new()), |(mut scopes, mut found), ()| {
            let Some(scope) = scopes.pop() else { return ControlFlow::Break(found) };
            let modules = scope.items.iter().filter_map(|item| match item {
                Item::Mod(module) => Some(module),
                _ => None,
            });
            let nested: Vec<Nest<'_>> = modules
                .filter_map(|module| {
                    let gated = scope.gate.and(Gate::of(&module.attrs));
                    let reached = scope.reach.and(Reach::of(&module.vis));
                    let name = module.ident.to_string();
                    let declared = || Declared {
                        name: name.clone(),
                        inline: scope.within.clone(),
                        path: Tree::path_attribute(&module.attrs),
                        gate: gated,
                        reach: reached,
                    };
                    found.extend(module.content.is_none().then(declared));
                    module.content.as_ref().map(|(_, inner)| {
                        let deeper: Vec<String> = scope.within.iter().cloned().chain([name.clone()]).collect();
                        Nest { items: inner, within: deeper, gate: gated, reach: reached }
                    })
                })
                .collect();
            scopes.extend(nested.into_iter().rev());
            ControlFlow::Continue((scopes, found))
        });
        match walked {
            ControlFlow::Break(found) | ControlFlow::Continue((_, found)) => found,
        }
    }

    fn child(&self, parent: &Module, declared: &Declared) -> Result<Module, Failure> {
        let real = &parent.real;
        let directory = real.parent().map_or_default(Path::to_path_buf);
        let own = match parent.nesting {
            Nesting::Beside => directory.clone(),
            Nesting::Below => directory.join(real.file_stem().unwrap_or_default()),
        };
        let nested = declared.inline.iter().fold(own, |inside, name| inside.join(name));
        let candidates: Vec<PathBuf> = match &declared.path {
            Some(path) if declared.inline.is_empty() => vec![directory.join(path)],
            Some(path) => vec![nested.join(path)],
            None => vec![
                nested.join(format!("{}.rs", declared.name)),
                nested.join(&declared.name).join(Reader::MODULE_FILE),
            ],
        };
        let chosen = candidates
            .iter()
            .map(|candidate| Tree::lexical(candidate))
            .find(|resolved| self.tree.text(resolved).is_some())
            .ok_or_else(|| Failure::Read {
                path: candidates.first().map_or_default(|first| self.tree.shown(first).to_path_buf()),
                source: FileFailure::Missing(io::Error::from(io::ErrorKind::NotFound)),
            })?;
        let nesting =
            if chosen.file_name() == Some(OsStr::new(Reader::MODULE_FILE)) { Nesting::Beside } else { Nesting::Below };
        Ok(Module {
            real: Arc::from(chosen),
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
