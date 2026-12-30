use std::collections::BTreeMap;
use std::{iter, mem};

use file_ports::Location;
use pipeline::Measure;

use crate::finding::{Findings, Found};
use crate::headline::Headline;
use crate::hooks::{Descent, Expanded, Hooks, Node};
use crate::lint::{Lint, Telling};
use crate::model::{Attribute, Constant, Expr, ExprKind, Macro, Module, Name, Text, Word};
use crate::source::{Place, Source};

#[derive(Debug)]
pub(crate) struct TestPaths<'file> {
    source: &'file Source,
    inline: Vec<Location>,
    consts: BTreeMap<Word, Text>,
    named: Vec<Word>,
    found: Vec<Found>,
}

impl TestPaths<'_> {
    const FIX: &'static str =
        "a test reads only its own crate: move a check of the repository to the CI job that owns it, or read a fixture";
    const PATH_ATTRIBUTE: &'static str = "path";
    const JOIN: &'static str = "join";
    const FILES: &'static str = "fs";
    const CALLED: [[&'static str; 2]; 3] = [["Path", "new"], ["PathBuf", "from"], ["Golden", "at"]];

    fn argued(&mut self, argument: Expr<'_>) {
        let peeled = iter::successors(Some(argument), |layer| match layer.kind() {
            ExprKind::Reference(reference) => Some(reference.expr()),
            _ => None,
        });
        match peeled.last().map(Expr::kind) {
            Some(ExprKind::Lit(literal)) => {
                let found = literal.text().and_then(|text| TestPaths::leaving(self.source, &text));
                self.found.joining(Vec::from_iter(found));
            }
            Some(ExprKind::Path(path)) => {
                self.named.joining(Vec::from_iter(path.names().next_back().map(Name::word)));
            }
            _ => {}
        }
    }

    fn entry(expr: Expr<'_>) -> Option<Vec<Expr<'_>>> {
        match expr.kind() {
            ExprKind::Call(call) => {
                let named = match call.func().kind() {
                    ExprKind::Path(path) => Some(path.words()),
                    _ => None,
                };
                let called = named.filter(|segments| {
                    let filed = segments.iter().rev().nth(1).is_some_and(|module| module == TestPaths::FILES);
                    let tail = || segments.iter().rev().take(2).rev();
                    filed || TestPaths::CALLED.iter().any(|entry| tail().eq(entry.iter()))
                });
                called.map(|_called| call.args().collect())
            }
            ExprKind::MethodCall(call) => (call.method() == TestPaths::JOIN).then(|| call.args().collect()),
            _ => None,
        }
    }

    fn told(text: &Text) -> Found {
        let written = text.to_string();
        Found::at(text.line(), format_args!("test path {written:?} leaves its crate"), TestPaths::FIX)
    }

    fn leaving(source: &Source, text: &Text) -> Option<Found> {
        let path = Location::from(text.to_string());
        let housed = path.absolute().is_none().then(|| source.housing(&path)).flatten();
        housed.is_none().then(|| TestPaths::told(text))
    }

    fn including(source: &Source, inline: Option<&Location>, text: &Text) -> Option<Found> {
        let path = Location::from(text.to_string());
        let housed = path.absolute().is_none().then(|| source.including(inline, &path)).flatten();
        housed.is_none().then(|| TestPaths::told(text))
    }
}

impl Hooks for TestPaths<'_> {
    const READS: &'static [Node] = &[Node::Expr, Node::Attribute, Node::Constant, Node::Module];

    fn expr(&mut self, expr: Expr<'_>) -> Descent {
        let entered = TestPaths::entry(expr).filter(|_| self.source.place() == Place::Tests);
        let _argued: usize = entered.into_iter().flatten().map(|argument| self.argued(argument)).count();
        Descent::Into
    }

    fn attribute(&mut self, attribute: Attribute<'_>) -> Descent {
        let tested = attribute.text(TestPaths::PATH_ATTRIBUTE).filter(|_| self.source.place() == Place::Tests);
        let included = tested.and_then(|text| TestPaths::including(self.source, self.inline.last(), &text));
        self.found.joining(Vec::from_iter(included));
        Descent::Over
    }

    fn constant(&mut self, constant: Constant<'_>) -> Descent {
        let text = match constant.value().kind() {
            ExprKind::Lit(literal) => literal.text(),
            _ => None,
        };
        let earlier = mem::take(&mut self.consts);
        self.consts = earlier.into_iter().chain(text.map(|written| (constant.name().word(), written))).collect();
        Descent::Into
    }

    fn module(&mut self, module: Module<'_>) -> Descent {
        let within = self.inline.last().cloned().unwrap_or_default();
        self.inline.joining(Vec::from_iter(module.inline().map(|name| within.join(name))));
        Descent::Into
    }

    fn left_module(&mut self, module: Module<'_>) {
        module.inline().map_or_default(|_name| {
            self.inline.pop();
        });
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Surface
    }
}

impl<'file> Lint<'file> for TestPaths<'file> {
    const HEADLINE: Headline = Headline::TestPaths;

    fn new(source: &'file Source) -> TestPaths<'file> {
        TestPaths { source, inline: Vec::new(), consts: BTreeMap::new(), named: Vec::new(), found: Vec::new() }
    }
}

impl<'file> Telling<'file> for TestPaths<'file> {
    type Fact = Findings;

    fn fact(mut self, source: &'file Source) -> Findings {
        let consts = &self.consts;
        let named = self.named.iter().filter_map(|name| consts.get(name));
        let leaving: Vec<Found> = named.filter_map(|text| TestPaths::leaving(self.source, text)).collect();
        self.found.joining(leaving);
        source.findings(TestPaths::HEADLINE, self.found)
    }
}
