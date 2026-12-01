use proc_macro2::{TokenStream, TokenTree};
use syn::spanned::Spanned;
use syn::{ItemMod, ItemUse, Macro, Path};

use crate::finding::{Findings, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::{Lint, Reads};
use crate::source::{Ported, Source};
use crate::use_leaf::UseLeaf;

#[derive(Debug)]
pub(crate) struct ProcessStarters {
    modules: Vec<Module>,
    open: Vec<usize>,
}

#[derive(Debug, Default)]
struct Module {
    ported: Option<Ported>,
    imports: Vec<Bound>,
    spelled: Vec<Spelled>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Bound {
    Command(String),
    Process(String),
}

#[derive(Debug)]
struct Spelled {
    line: usize,
    segments: Vec<String>,
}

#[derive(Debug, Default)]
struct Run {
    segments: Vec<String>,
    line: Option<usize>,
    colons: usize,
    found: Vec<Spelled>,
}

impl ProcessStarters {
    const PORTS: &'static str = "ports";
    const PROCESS: &'static str = "process";
    const COMMAND: &'static str = "Command";
    const NEW: &'static str = "new";
    const STD: &'static str = "std";
    const OWN: &'static str = "self";

    fn scanning(ported: Option<Ported>) -> ProcessStarters {
        ProcessStarters { modules: vec![Module { ported, ..Module::default() }], open: vec![0] }
    }

    fn current(&mut self) -> Option<&mut Module> {
        let at = self.open.last().copied();
        at.and_then(|index| self.modules.get_mut(index))
    }

    fn starts(&self) -> Vec<usize> {
        self.modules
            .iter()
            .flat_map(|module| module.spelled.iter().filter_map(|spelled| spelled.started(&module.imports)))
            .collect()
    }
}

impl Spelled {
    fn started(&self, imports: &[Bound]) -> Option<usize> {
        let (_new, rest) = self.segments.split_last().filter(|(last, _)| *last == ProcessStarters::NEW)?;
        let (owner, ahead) = rest.split_last()?;
        let command = Bound::Command(owner.clone());
        let imported = imports.iter().find(|bound| **bound == command).map(|_bound| self.line);
        let qualified = ahead
            .last()
            .filter(|_| owner == ProcessStarters::COMMAND)
            .filter(|module| {
                *module == ProcessStarters::PROCESS || imports.contains(&Bound::Process((*module).clone()))
            })
            .map(|_module| self.line);
        imported.or(qualified)
    }
}

impl Bound {
    fn of_leaf(leaf: &UseLeaf<'_>) -> Option<Bound> {
        let parent = leaf.path().last()?.to_string();
        let end = leaf.end();
        let spelled = end.original.zip(end.bound);
        spelled.map_or_else(
            || (parent == ProcessStarters::PROCESS).then(|| Bound::Command(ProcessStarters::COMMAND.to_owned())),
            |(original, bound)| Bound::named(&parent, &original.to_string(), bound.to_string()),
        )
    }

    fn named(parent: &str, original: &str, bound: String) -> Option<Bound> {
        let in_process = parent == ProcessStarters::PROCESS;
        let itself = in_process && original == ProcessStarters::OWN;
        let from_std = parent == ProcessStarters::STD && original == ProcessStarters::PROCESS;
        let module_name =
            if bound == ProcessStarters::OWN { ProcessStarters::PROCESS.to_owned() } else { bound.clone() };
        let module = (itself || from_std).then_some(Bound::Process(module_name));
        let command = (in_process && original == ProcessStarters::COMMAND).then_some(Bound::Command(bound));
        command.or(module)
    }
}

impl Run {
    const SEPARATOR: usize = 2;
    const COLON: char = ':';

    fn scanned(tokens: TokenStream) -> Vec<Spelled> {
        tokens.into_iter().fold(Run::default(), Run::read).ended().found
    }

    fn read(self, tree: TokenTree) -> Run {
        match tree {
            TokenTree::Group(group) => {
                let Run { found, .. } = self.ended();
                Run { found: found.into_iter().chain(Run::scanned(group.stream())).collect(), ..Run::default() }
            }
            TokenTree::Ident(ident) => {
                let joined = self.segments.is_empty() || self.colons == Run::SEPARATOR;
                let run = if joined { self } else { self.ended() };
                Run {
                    line: run.line.or(Some(ident.span().start().line)),
                    segments: run.segments.into_iter().chain([ident.to_string()]).collect(),
                    colons: 0,
                    found: run.found,
                }
            }
            TokenTree::Punct(punct) if punct.as_char() == Run::COLON => Run { colons: self.colons + 1, ..self },
            TokenTree::Punct(_) | TokenTree::Literal(_) => self.ended(),
        }
    }

    fn ended(self) -> Run {
        let Run { segments, line, colons, found } = self;
        let whole = line.filter(|_| colons == 0 && segments.len() >= Run::SEPARATOR);
        let spelled = whole.map(|at| Spelled { line: at, segments });
        Run { found: found.into_iter().chain(spelled).collect(), ..Run::default() }
    }
}

impl Hooks for ProcessStarters {
    fn item_mod(&mut self, module: &ItemMod) -> Descent {
        let named = (module.ident == ProcessStarters::PORTS).then_some(Ported::Module);
        let ported = named.or(self.current().and_then(|enclosing| enclosing.ported));
        self.open.push(self.modules.len());
        self.modules.push(Module { ported, ..Module::default() });
        Descent::Into
    }

    fn left_item_mod(&mut self, _: &ItemMod) {
        self.open.pop();
    }

    fn item_use(&mut self, item: &ItemUse) -> Descent {
        let imports = UseLeaf::of_tree(&item.tree).iter().filter_map(Bound::of_leaf).collect::<Vec<Bound>>();
        self.current().map_or_default(|module| module.imports.extend(imports));
        Descent::Over
    }

    fn path(&mut self, path: &Path) -> Descent {
        let spelled = Spelled {
            line: path.span().start().line,
            segments: path.segments.iter().map(|segment| segment.ident.to_string()).collect(),
        };
        let admitted = self.current().filter(|module| module.ported.is_none());
        admitted.map_or_default(|module| module.spelled.push(spelled));
        Descent::Into
    }

    fn macro_called(&mut self, invocation: &Macro) -> Expanded {
        let spoken = Run::scanned(invocation.tokens.clone());
        let admitted = self.current().filter(|module| module.ported.is_none());
        admitted.map_or_default(|module| module.spelled.extend(spoken));
        Expanded::Nothing
    }
}

impl<'file> Lint<'file> for ProcessStarters {
    const HEADLINE: &'static str = "only ports start processes";
    const READS: Reads = Reads::Every;

    type Fact = Findings;

    fn new(source: &'file Source) -> ProcessStarters {
        ProcessStarters::scanning(source.ported())
    }

    fn fact(self, source: &'file Source) -> Findings {
        let found = self.starts().into_iter().map(|line| {
            Found::at(
                line,
                "starts a std::process::Command",
                "move it behind a port: a crate whose name ends in ports, or a module named ports",
            )
        });
        Findings::found(ProcessStarters::HEADLINE, source.shown(), found.collect())
    }
}
