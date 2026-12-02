use invariants::Ignoring;
use proc_macro2::{TokenStream, TokenTree};
use syn::{Expr, ExprCall, ItemMod, ItemUse, LitStr, Macro, Path};

use crate::finding::{Findings, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::ignored::Ignored;
use crate::lint::{Lint, Reads};
use crate::source::{Place, Ported, Source};
use crate::use_leaf::UseLeaf;

#[derive(Debug)]
pub(crate) struct ProcessStarters {
    ported: Option<Ported>,
    modules: Vec<Module>,
    open: Vec<usize>,
    own: Vec<String>,
    wired: Vec<usize>,
}

#[derive(Debug, Default)]
struct Module {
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
    const PROCESS: &'static str = "process";
    const COMMAND: &'static str = "Command";
    const NEW: &'static str = "new";
    const STD: &'static str = "std";
    const OWN: &'static str = "self";

    const ENVIRONMENT: &'static str = "env";
    const BINARY: &'static str = "CARGO_BIN_EXE_";

    fn line(path: &Path) -> usize {
        let colon = path.leading_colon.and_then(|colon| colon.spans.first().copied());
        let first = colon.or_else(|| path.segments.first().map(|segment| segment.ident.span()));
        first.map_or_default(|span| span.start().line)
    }

    fn scanning(ported: Option<Ported>, own: Vec<String>) -> ProcessStarters {
        ProcessStarters { ported, modules: vec![Module::default()], open: vec![0], own, wired: Vec::new() }
    }

    fn own_binary(&self, call: &ExprCall) -> Option<usize> {
        let Expr::Path(function) = call.func.as_ref() else { return None };
        let named: Vec<String> = function.path.segments.iter().map(|segment| segment.ident.to_string()).collect();
        let spelled = Spelled { line: ProcessStarters::line(&function.path), segments: named };
        let imports: Vec<Bound> = self.modules.iter().flat_map(|module| module.imports.clone()).collect();
        let line = spelled.started(&imports)?;
        let [Expr::Macro(argument)] = call.args.iter().collect::<Vec<&Expr>>()[..] else { return None };
        Some(&argument.mac).filter(|invoked| invoked.path.is_ident(ProcessStarters::ENVIRONMENT))?;
        let variable = argument.mac.parse_body::<LitStr>().ignoring(Ignored::Unparsed)?.value();
        let own = self.own.iter().any(|binary| variable == format!("{}{binary}", ProcessStarters::BINARY));
        own.then_some(line)
    }

    fn current(&mut self) -> Option<&mut Module> {
        let at = self.open.last().copied();
        at.and_then(|index| self.modules.get_mut(index))
    }

    fn starts(&self) -> Vec<usize> {
        let unported = self.modules.iter().filter(|_module| self.ported.is_none());
        unported
            .flat_map(|module| module.spelled.iter().filter_map(|spelled| spelled.started(&module.imports)))
            .filter(|line| !self.wired.contains(line))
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

#[derive::hooked]
impl Hooks for ProcessStarters {
    fn item_mod(&mut self, _: &ItemMod) -> Descent {
        self.open.push(self.modules.len());
        self.modules.push(Module::default());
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
            line: ProcessStarters::line(path),
            segments: path.segments.iter().map(|segment| segment.ident.to_string()).collect(),
        };
        self.current().map_or_default(|module| module.spelled.push(spelled));
        Descent::Into
    }

    fn expr(&mut self, node: &Expr) -> Descent {
        let wired = match node {
            Expr::Call(call) => self.own_binary(call),
            _ => None,
        };
        self.wired.extend(wired);
        Descent::Into
    }

    fn macro_called(&mut self, invocation: &Macro) -> Expanded {
        let spoken = Run::scanned(invocation.tokens.clone());
        self.current().map_or_default(|module| module.spelled.extend(spoken));
        Expanded::Nothing
    }
}

impl<'file> Lint<'file> for ProcessStarters {
    const HEADLINE: &'static str = "only ports start processes";
    const READS: Reads = Reads::Every;

    type Fact = Findings;

    fn new(source: &'file Source) -> ProcessStarters {
        let own = match source.place() {
            Place::Tests => source.package().binaries().to_vec(),
            Place::Shipped | Place::Elsewhere => Vec::new(),
        };
        ProcessStarters::scanning(source.ported(), own)
    }

    fn fact(self, source: &'file Source) -> Findings {
        let found = self.starts().into_iter().map(|line| {
            Found::at(
                line,
                "starts a std::process::Command",
                "move it behind a port: a crate whose [package.metadata.port.owns] claims std::process::Command",
            )
        });
        Findings::found(ProcessStarters::HEADLINE, source.shown(), found.collect())
    }
}
