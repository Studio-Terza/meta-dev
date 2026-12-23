use std::collections::BTreeMap;
use std::{iter, mem};

use file_ports::{Location, Naming, Part};
use pipeline::Gathered;

use crate::claims::Place;
use crate::finding::{Findings, Found};
use crate::hooks::{Descent, Expanded, Hooks, Node, Nodes};
use crate::known::Known;
use crate::lint::{Lint, Telling};
use crate::model::{Attribute, Constant, Expr, ExprKind, LiteralKind, Macro, Module, Name, Text};
use crate::named::Named;
use crate::source::Source;

#[derive(Debug)]
pub(crate) struct TestPaths {
    place: Place,
    from: Base,
    consts: BTreeMap<Named, Text>,
    named: Gathered<Named>,
    found: Gathered<Found>,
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
    const MODULE_FILE: &'static str = "mod.rs";
    const JOIN: &'static str = "join";
    const FILES: &'static str = "fs";
    const CALLED: [[&'static str; 2]; 3] = [["Path", "new"], ["PathBuf", "from"], ["Golden", "at"]];

    fn landed(base: usize, written: &str) -> Option<usize> {
        let path = Location::from(written);
        let stepped = path.components().scan(Some(base), |depth, step| {
            *depth = depth.and_then(|at| match step {
                Part::Up => at.checked_sub(1),
                Part::Named(_) => at.checked_add(1),
                Part::Current => Some(at),
                Part::Root => None,
            });
            Some(*depth)
        });
        stepped.last().unwrap_or(Some(base))
    }

    fn leaving(base: usize, text: &Text) -> Option<Found> {
        let leaving = Some(text).filter(|written| TestPaths::landed(base, &written.value).is_none());
        leaving.map(|written| {
            written.line.found(format_args!("test path {:?} leaves its crate", written.value), TestPaths::FIX)
        })
    }

    fn argued(&mut self, argument: Expr<'_>) {
        let peeled = iter::successors(Some(argument), |layer| match layer.kind() {
            ExprKind::Reference(reference) => Some(reference.expr()),
            _ => None,
        });
        match peeled.last().map(Expr::kind) {
            Some(ExprKind::Lit(literal)) => {
                let found = TestPaths::literal(literal.kind()).and_then(|text| TestPaths::leaving(0, &text));
                self.found.gathering(Vec::from_iter(found));
            }
            Some(ExprKind::Path(path)) => {
                self.named.gathering(Vec::from_iter(path.names().next_back().map(Name::text)));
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
                    let tail: Vec<&str> = segments.iter().rev().take(2).rev().map(Named::read).collect();
                    let filed = segments.iter().rev().nth(1).is_some_and(|module| module.read() == TestPaths::FILES);
                    filed || TestPaths::CALLED.iter().any(|entry| entry.as_slice() == tail.as_slice())
                });
                called.map(|_called| call.args().collect())
            }
            ExprKind::MethodCall(call) => (call.method() == TestPaths::JOIN).then(|| call.args().collect()),
            _ => None,
        }
    }

    fn literal(kind: LiteralKind) -> Option<Text> {
        match kind {
            LiteralKind::Text(text) => Some(text),
            LiteralKind::Integer(_) | LiteralKind::Flag | LiteralKind::Other => None,
        }
    }
}

impl Base {
    fn of(source: &Source) -> Base {
        let inside = source.inside();
        let directory = inside.as_ref().and_then(Location::parent);
        let file = directory.map_or(0, |housed| housed.components().count());
        let module_file = inside
            .as_ref()
            .and_then(|housed| housed.name(Naming::Whole))
            .filter(|name| *name == TestPaths::MODULE_FILE);
        let named = usize::from(module_file.is_none() && source.crate_root().is_none());
        Base { file, named, inline: 0 }
    }

    fn leaving(self, text: &Text) -> Option<Found> {
        let depth = match self.inline {
            0 => self.file,
            nested => self.file + self.named + nested,
        };
        TestPaths::leaving(depth, text)
    }
}

impl Hooks for TestPaths {
    const READS: Nodes = Nodes::of(&[Node::Expr, Node::Attribute, Node::Constant, Node::Module, Node::Macro]);

    fn expr(&mut self, expr: Expr<'_>) -> Descent {
        let entered = TestPaths::entry(expr).filter(|_| self.place == Place::Tests);
        let _argued: usize = entered.into_iter().flatten().map(|argument| self.argued(argument)).count();
        Descent::Into
    }

    fn attribute(&mut self, attribute: Attribute<'_>) -> Descent {
        let tested = attribute.text(Known::Path).filter(|_| self.place == Place::Tests);
        self.found.gathering(Vec::from_iter(tested.and_then(|text| self.from.leaving(&text))));
        Descent::Over
    }

    fn constant(&mut self, constant: Constant<'_>) -> Descent {
        let text = match constant.value().kind() {
            ExprKind::Lit(literal) => TestPaths::literal(literal.kind()),
            _ => None,
        };
        let earlier = mem::take(&mut self.consts);
        self.consts = earlier.into_iter().chain(text.map(|written| (constant.name().text(), written))).collect();
        Descent::Into
    }

    fn module(&mut self, module: Module<'_>) -> Descent {
        self.from.inline += module.items().iter().count();
        Descent::Into
    }

    fn left_module(&mut self, module: Module<'_>) {
        self.from.inline -= module.items().iter().count();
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
            from: Base::of(source),
            consts: BTreeMap::new(),
            named: Gathered::default(),
            found: Gathered::default(),
        }
    }
}

impl<'file> Telling<'file> for TestPaths {
    type Fact = Findings;

    fn fact(mut self, source: &'file Source) -> Findings {
        let consts = &self.consts;
        let named = self.named.iter().filter_map(|name| consts.get(name));
        let leaving: Vec<Found> = named.filter_map(|text| TestPaths::leaving(0, text)).collect();
        self.found.gathering(leaving);
        source.flagged(TestPaths::HEADLINE, self.found)
    }
}
