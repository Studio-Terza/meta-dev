use std::collections::BTreeMap;
use std::{iter, mem};

use file_ports::{Location, Part};
use pipeline::Measure;

use crate::finding::{Findings, Found};
use crate::hooks::{Descent, Expanded, Hooks, Node};
use crate::lint::{Lint, Telling};
use crate::model::{Attribute, Constant, Expr, ExprKind, Macro, Module, Name, Text};
use crate::source::{Place, Source};

#[derive(Debug)]
pub(crate) struct TestPaths {
    place: Place,
    from: Base,
    consts: BTreeMap<String, Text>,
    named: Vec<String>,
    found: Vec<Found>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Base {
    file: usize,
    named: usize,
    inline: usize,
}

impl TestPaths {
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
                let found = literal.text().and_then(|text| Base::TOP.leaving(&text));
                self.found.joining(Vec::from_iter(found));
            }
            Some(ExprKind::Path(path)) => {
                self.named.joining(Vec::from_iter(path.names().next_back().map(Name::text)));
            }
            _ => {}
        }
    }

    fn entry(expr: Expr<'_>) -> Option<Vec<Expr<'_>>> {
        match expr.kind() {
            ExprKind::Call(call) => {
                let named = match call.func().kind() {
                    ExprKind::Path(path) => Some(path.spelled()),
                    _ => None,
                };
                let called = named.filter(|segments| {
                    let tail: Vec<&str> = segments.iter().rev().take(2).rev().map(String::as_str).collect();
                    let filed = segments.iter().rev().nth(1).is_some_and(|module| module == TestPaths::FILES);
                    filed || TestPaths::CALLED.iter().any(|entry| entry.as_slice() == tail.as_slice())
                });
                called.map(|_called| call.args().collect())
            }
            ExprKind::MethodCall(call) => (call.method() == TestPaths::JOIN).then(|| call.args().collect()),
            _ => None,
        }
    }
}

impl Base {
    const TOP: Base = Base { file: 0, named: 0, inline: 0 };

    fn leaving(self, text: &Text) -> Option<Found> {
        let base = match self.inline {
            0 => self.file,
            nested => self.file + self.named + nested,
        };
        let written = text.to_string();
        let path = Location::from(written.as_str());
        let stepped = path.components().scan(Some(base), |depth, step| {
            *depth = depth.and_then(|at| match step {
                Part::Up => at.checked_sub(1),
                Part::Named(_) => at.checked_add(1),
                Part::Current => Some(at),
                Part::Root => None,
            });
            Some(*depth)
        });
        match stepped.last().unwrap_or(Some(base)) {
            Some(_inside) => None,
            None => Some(text.told(format_args!("test path {written:?} leaves its crate"), TestPaths::FIX)),
        }
    }
}

impl Hooks for TestPaths {
    const READS: &'static [Node] = &[Node::Expr, Node::Attribute, Node::Constant, Node::Module];

    fn expr(&mut self, expr: Expr<'_>) -> Descent {
        let entered = TestPaths::entry(expr).filter(|_| self.place == Place::Tests);
        let _argued: usize = entered.into_iter().flatten().map(|argument| self.argued(argument)).count();
        Descent::Into
    }

    fn attribute(&mut self, attribute: Attribute<'_>) -> Descent {
        let tested = attribute.text(TestPaths::PATH_ATTRIBUTE).filter(|_| self.place == Place::Tests);
        let base = self.from;
        self.found.joining(Vec::from_iter(tested.and_then(|text| base.leaving(&text))));
        Descent::Over
    }

    fn constant(&mut self, constant: Constant<'_>) -> Descent {
        let text = match constant.value().kind() {
            ExprKind::Lit(literal) => literal.text(),
            _ => None,
        };
        let earlier = mem::take(&mut self.consts);
        self.consts = earlier.into_iter().chain(text.map(|written| (constant.name().text(), written))).collect();
        Descent::Into
    }

    fn module(&mut self, module: Module<'_>) -> Descent {
        self.from.inline += module.inline();
        Descent::Into
    }

    fn left_module(&mut self, module: Module<'_>) {
        self.from.inline -= module.inline();
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Surface
    }
}

impl<'file> Lint<'file> for TestPaths {
    const HEADLINE: &'static str = "no test reads the workspace: a test path never climbs out of its crate";

    fn new(source: &'file Source) -> TestPaths {
        TestPaths {
            place: source.place(),
            from: Base { file: source.depth(), named: source.nested(), inline: 0 },
            consts: BTreeMap::new(),
            named: Vec::new(),
            found: Vec::new(),
        }
    }
}

impl<'file> Telling<'file> for TestPaths {
    type Fact = Findings;

    fn fact(mut self, source: &'file Source) -> Findings {
        let consts = &self.consts;
        let named = self.named.iter().filter_map(|name| consts.get(name));
        let leaving: Vec<Found> = named.filter_map(|text| Base::TOP.leaving(text)).collect();
        self.found.joining(leaving);
        source.findings(TestPaths::HEADLINE, self.found)
    }
}
