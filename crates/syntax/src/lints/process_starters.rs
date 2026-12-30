use file_ports::Line;
use pipeline::{Measure, Stepping, Walk};

use crate::finding::{Findings, Found};
use crate::headline::Headline;
use crate::hooks::{Descent, Expanded, Hooks, Node};
use crate::lint::{Lint, Telling};
use crate::model::{Call, Expr, ExprKind, Macro, Path, Stream, Token, Use, UseLeaf, Word};
use crate::source::{Place, Source};

#[derive(Debug)]
pub(crate) struct ProcessStarters<'file> {
    source: &'file Source,
    modules: Vec<Module>,
    open: Vec<usize>,
    wired: Vec<Spelled>,
}

pipeline::measured! {
    #[derive(Debug)]
    struct Module {
        imports: Vec<Bound>,
        spelled: Vec<Spelled>,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Bound {
    Command(Word),
    Process(Word),
}

#[derive(Debug)]
struct Spelled {
    line: Line,
    segments: Vec<Word>,
}

#[derive(Debug, Default)]
struct Run {
    segments: Vec<Word>,
    line: Option<Line>,
    colons: usize,
    found: Vec<Spelled>,
}

impl ProcessStarters<'_> {
    const PROCESS: &'static str = "process";
    const COMMAND: &'static str = "Command";
    const NEW: &'static str = "new";
    const STD: &'static str = "std";

    const ENVIRONMENT: &'static str = "env";
    const FIX: &'static str =
        "move it behind a port: a crate whose [package.metadata.port.owns] claims std::process::Command";

    fn building<'held>(source: &'held Source, call: Call<'_>) -> Option<&'held Source> {
        let arguments: Vec<ExprKind<'_>> = call.args().map(Expr::kind).collect();
        let [ExprKind::Macro(argument)] = arguments[..] else { return None };
        argument.path().single().filter(|invoked| *invoked == ProcessStarters::ENVIRONMENT)?;
        let tested = Some(source).filter(|held| held.place() == Place::Tests)?;
        tested.building(&argument.text()?.to_string())
    }

    fn wire(&mut self, node: Expr<'_>) {
        let ExprKind::Call(call) = node.kind() else { return };
        let called = match call.func().kind() {
            ExprKind::Path(function) => Some(Spelled { line: function.line(), segments: function.words() }),
            _ => None,
        };
        let imports: Vec<Bound> = self.modules.iter().flat_map(|module| module.imports.clone()).collect();
        let starting = called.filter(|spelled| spelled.started(&imports).is_some());
        let own = starting.filter(|_spelled| ProcessStarters::building(self.source, call).is_some());
        self.wired.joining(Vec::from_iter(own));
    }

    fn noted(&mut self, noted: Module) {
        let at = self.open.last().copied();
        let current = at.and_then(|index| self.modules.get_mut(index));
        current.map_or_default(|module| module.joining(noted));
    }

    fn starts(&self) -> Vec<Found> {
        let unported = self.modules.iter().filter(|_module| self.source.ported().is_none());
        unported
            .flat_map(|module| module.spelled.iter().filter_map(|spelled| spelled.started(&module.imports)))
            .filter(|spelled| self.wired.iter().all(|wired| wired.line != spelled.line))
            .map(|spelled| Found::at(spelled.line, "starts a std::process::Command", ProcessStarters::FIX))
            .collect()
    }
}

impl Spelled {
    fn started(&self, imports: &[Bound]) -> Option<&Spelled> {
        let (_new, rest) = self.segments.split_last().filter(|(last, _)| *last == ProcessStarters::NEW)?;
        let (owner, ahead) = rest.split_last()?;
        let command = Bound::Command(owner.clone());
        let imported = imports.iter().find(|bound| **bound == command).map(|_bound| self);
        let qualified = ahead
            .last()
            .filter(|_| owner == ProcessStarters::COMMAND)
            .filter(|module| {
                *module == ProcessStarters::PROCESS || imports.contains(&Bound::Process((*module).clone()))
            })
            .map(|_module| self);
        imported.or(qualified)
    }
}

impl Bound {
    fn of_leaf(leaf: &UseLeaf<'_>) -> Option<Bound> {
        let [std, process, command] =
            [ProcessStarters::STD, ProcessStarters::PROCESS, ProcessStarters::COMMAND].map(Word::from);
        let bound = leaf.binding(process.clone(), command).map(Bound::Command);
        bound.or_else(|| leaf.binding(std, process).map(Bound::Process))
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
                    segments: run.segments.into_iter().chain([word]).collect(),
                    colons: 0,
                    found: run.found,
                }
            }
            Token::Mark(mark) if mark == Run::COLON => Run { colons: self.colons + 1, ..self },
            Token::Mark(_) | Token::Literal(_) => self.ended(),
        }
    }
}

impl Hooks for ProcessStarters<'_> {
    const READS: &'static [Node] = &[Node::Module, Node::Use, Node::Path, Node::Expr];

    fn module(&mut self, _: crate::model::Module<'_>) -> Descent {
        self.open.joining(vec![self.modules.len()]);
        self.modules.joining(vec![Module::default()]);
        Descent::Into
    }

    fn left_module(&mut self, _: crate::model::Module<'_>) {
        self.open.pop();
    }

    fn import(&mut self, item: Use<'_>) -> Descent {
        let imports = item.leaves().iter().filter_map(Bound::of_leaf).collect();
        self.noted(Module { imports, spelled: Vec::new() });
        Descent::Over
    }

    fn path(&mut self, path: Path<'_>) -> Descent {
        let spelled = Spelled { line: path.line(), segments: path.words() };
        self.noted(Module { imports: Vec::new(), spelled: vec![spelled] });
        Descent::Into
    }

    fn expr(&mut self, node: Expr<'_>) -> Descent {
        self.wire(node);
        Descent::Into
    }

    fn macro_called(&mut self, invocation: Macro<'_>) -> Expanded {
        self.noted(Module { imports: Vec::new(), spelled: Run::scanned(&invocation.tokens()) });
        Expanded::Nothing
    }
}

impl<'file> Lint<'file> for ProcessStarters<'file> {
    const HEADLINE: Headline = Headline::ProcessStarters;

    fn new(source: &'file Source) -> ProcessStarters<'file> {
        ProcessStarters { source, modules: vec![Module::default()], open: vec![0], wired: Vec::new() }
    }
}

impl<'file> Telling<'file> for ProcessStarters<'file> {
    type Fact = Findings;

    fn fact(self, source: &'file Source) -> Findings {
        source.findings(ProcessStarters::HEADLINE, self.starts())
    }
}
