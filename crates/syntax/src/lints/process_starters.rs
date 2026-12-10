use pipeline::{Measure, Stepping, Walk};

use crate::finding::{Findings, Found};
use crate::hooks::{Descent, Expanded, reads};
use crate::lint::{Lint, Telling};
use crate::model::{Call, Expr, ExprKind, Macro, Path, Stream, Token, Use, UseLeaf};
use crate::source::{Place, Ported, Source};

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

    fn scanning(ported: Option<Ported>, own: Vec<String>) -> ProcessStarters {
        ProcessStarters { ported, modules: vec![Module::default()], open: vec![0], own, wired: Vec::new() }
    }

    fn own_binary(&self, call: Call<'_>) -> Option<usize> {
        let ExprKind::Path(function) = call.func().kind() else { return None };
        let spelled = Spelled { line: function.line(), segments: function.spelled() };
        let imports: Vec<Bound> = self.modules.iter().flat_map(|module| module.imports.clone()).collect();
        let line = spelled.started(&imports)?;
        let arguments: Vec<ExprKind<'_>> = call.args().map(Expr::kind).collect();
        let [ExprKind::Macro(argument)] = arguments[..] else { return None };
        argument.path().single().filter(|invoked| *invoked == ProcessStarters::ENVIRONMENT)?;
        let variable = argument.text()?;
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
        let parent = leaf.path().last()?.text();
        let end = leaf.end();
        let spelled = end.original.zip(end.bound);
        spelled.map_or_else(
            || (parent == ProcessStarters::PROCESS).then(|| Bound::Command(ProcessStarters::COMMAND.to_owned())),
            |(original, bound)| Bound::named(&parent, &original.text(), bound.text()),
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

    fn scanned(tokens: &Stream) -> Vec<Spelled> {
        Walk::stepped(Run::default(), tokens.trees()).ended().found
    }

    fn ended(self) -> Run {
        let Run { segments, line, colons, found } = self;
        let whole = line.filter(|_| colons == 0 && segments.len() >= Run::SEPARATOR);
        let spelled = whole.map(|at| Spelled { line: at, segments });
        Run { found: found.into_iter().chain(spelled).collect(), ..Run::default() }
    }
}

impl Stepping for Run {
    type Item = Token;

    fn stepped(self, tree: Token) -> Run {
        match tree {
            Token::Group(group) => {
                let Run { found, .. } = self.ended();
                Run { found: found.into_iter().chain(Run::scanned(&group)).collect(), ..Run::default() }
            }
            Token::Word(word) => {
                let joined = self.segments.is_empty() || self.colons == Run::SEPARATOR;
                let run = if joined { self } else { self.ended() };
                Run {
                    line: run.line.or(Some(word.line())),
                    segments: run.segments.into_iter().chain([word.text()]).collect(),
                    colons: 0,
                    found: run.found,
                }
            }
            Token::Mark(mark) if mark == Run::COLON => Run { colons: self.colons + 1, ..self },
            Token::Mark(_) | Token::Literal(_) => self.ended(),
        }
    }
}

reads! {
    impl Hooks for ProcessStarters {
        fn module(&mut self, _: crate::model::Module<'_>) -> Descent {
            self.open.joining(vec![self.modules.len()]);
            self.modules.joining(vec![Module::default()]);
            Descent::Into
        }

        fn left_module(&mut self, _: crate::model::Module<'_>) {
            self.open.pop();
        }

        fn import(&mut self, item: Use<'_>) -> Descent {
            let imports = item.leaves().iter().filter_map(Bound::of_leaf).collect::<Vec<Bound>>();
            self.current().map_or_default(|module| module.imports.joining(imports));
            Descent::Over
        }

        fn path(&mut self, path: Path<'_>) -> Descent {
            let spelled = Spelled { line: path.line(), segments: path.spelled() };
            self.current().map_or_default(|module| module.spelled.joining(vec![spelled]));
            Descent::Into
        }

        fn expr(&mut self, node: Expr<'_>) -> Descent {
            let wired = match node.kind() {
                ExprKind::Call(call) => self.own_binary(call),
                _ => None,
            };
            self.wired.joining(Vec::from_iter(wired));
            Descent::Into
        }

        fn macro_called(&mut self, invocation: Macro<'_>) -> Expanded {
            let spoken = Run::scanned(&invocation.tokens());
            self.current().map_or_default(|module| module.spelled.joining(spoken));
            Expanded::Nothing
        }
    }
}

impl<'file> Lint<'file> for ProcessStarters {
    const HEADLINE: &'static str = "only ports start processes";

    fn new(source: &'file Source) -> ProcessStarters {
        let own = match source.place() {
            Place::Tests => source.package().binaries().to_vec(),
            Place::Shipped | Place::Elsewhere => Vec::new(),
        };
        ProcessStarters::scanning(source.ported(), own)
    }
}

impl<'file> Telling<'file> for ProcessStarters {
    type Fact = Findings;

    fn fact(self, source: &'file Source) -> Findings {
        let found = self.starts().into_iter().map(|line| {
            Found::at(
                line,
                "starts a std::process::Command",
                "move it behind a port: a crate whose [package.metadata.port.owns] claims std::process::Command",
            )
        });
        Findings::found(ProcessStarters::HEADLINE, source.shown(), found.collect::<Vec<Found>>())
    }
}
