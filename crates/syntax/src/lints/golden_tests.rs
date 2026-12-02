use std::collections::BTreeSet;
use std::mem;
use std::sync::Arc;

use file_ports::Naming;
use newtype::{Newtype, Serialize};

use crate::finding::Finding;
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::{Fact, Lint, Reads};
use crate::model::{Expr, ExprKind, Function, Macro, Module};
use crate::source::{Place, Source};
use crate::workspace::Package;

#[derive(derive::Ours, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub struct GoldenTest {
    package: Named,
    binary: Named,
    name: Named,
}

#[derive(Newtype, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Named(String);

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct GoldenFacts {
        tests: BTreeSet<GoldenTest>,
    }
}

#[derive(Debug)]
pub(crate) struct GoldenTests<'file> {
    source: &'file Source,
    inline: Vec<String>,
    testing: Option<String>,
    golden: BTreeSet<String>,
}

impl GoldenTests<'_> {
    const PORT: &'static str = "test_failure";
    const MACROS: [&'static str; 2] = ["golden", "cases"];
    const CALLED: [[&'static str; 2]; 2] = [["Golden", "of"], ["Cases", "read"]];
    const MAIN: &'static str = "main";
    const SEPARATOR: &'static str = "::";

    fn binary(&self) -> String {
        let root = self.source.module().crate_root();
        let stem = root.name(Naming::Stem).map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
        let parent = root.parent();
        let folder = parent
            .as_ref()
            .and_then(|folder| folder.name(Naming::Whole))
            .map(|name| name.to_string_lossy().into_owned());
        match folder.filter(|_folder| stem == GoldenTests::MAIN) {
            Some(named) => named,
            None => stem,
        }
    }

    fn compared<Found>(&mut self, found: Option<Found>) {
        self.golden.extend(found.and(self.testing.clone()));
    }
}

impl GoldenFacts {
    pub(crate) fn listed(&mut self) -> BTreeSet<GoldenTest> {
        mem::take(&mut self.tests)
    }
}

#[derive::hooked]
impl Hooks for GoldenTests<'_> {
    fn module(&mut self, module: Module<'_>) -> Descent {
        self.inline.push(module.name().text());
        Descent::Into
    }

    fn left_module(&mut self, _: Module<'_>) {
        self.inline.pop();
    }

    fn function(&mut self, function: Function<'_>) -> Descent {
        let marked = function.attributes().test_mark().filter(|_mark| self.source.place() == Place::Tests);
        let named = marked.map(|_mark| {
            let within = self.source.module().names().iter().chain(&self.inline);
            within.cloned().chain([function.signature().name().text()]).collect::<Vec<String>>()
        });
        self.testing = named.map(|names| names.join(GoldenTests::SEPARATOR)).or_else(|| self.testing.take());
        Descent::Into
    }

    fn left_function(&mut self, function: Function<'_>) {
        let marked = function.attributes().test_mark();
        self.testing = self.testing.take().filter(|_testing| marked.is_none());
    }

    fn expr(&mut self, expr: Expr<'_>) -> Descent {
        let called = match expr.kind() {
            ExprKind::Call(call) => match call.func().kind() {
                ExprKind::Path(path) => Some(path.spelled()),
                _ => None,
            },
            _ => None,
        };
        let golden = called.filter(|spelled| {
            let tail: Vec<&str> = spelled.iter().rev().take(2).rev().map(String::as_str).collect();
            GoldenTests::CALLED.iter().any(|entry| entry.as_slice() == tail.as_slice())
        });
        self.compared(golden);
        Descent::Into
    }

    fn macro_called(&mut self, invocation: Macro<'_>) -> Expanded {
        let path = invocation.path();
        let port = path.names().next().filter(|first| *first == GoldenTests::PORT);
        let golden =
            port.and(path.names().next_back()).filter(|last| GoldenTests::MACROS.iter().any(|name| *last == *name));
        self.compared(golden);
        Expanded::Surface
    }
}

impl<'file> Lint<'file> for GoldenTests<'file> {
    const HEADLINE: &'static str = "a golden test compares its output through test_failure's goldens or cases";
    const READS: Reads = Reads::All;

    type Fact = GoldenFacts;

    fn new(source: &'file Source) -> GoldenTests<'file> {
        GoldenTests { source, inline: Vec::new(), testing: None, golden: BTreeSet::new() }
    }

    fn fact(self, _: &'file Source) -> GoldenFacts {
        let package = Named(self.source.package().name().to_owned());
        let binary = Named(self.binary());
        let tests = self.golden.into_iter().map(|name| GoldenTest {
            package: package.clone(),
            binary: binary.clone(),
            name: Named(name),
        });
        GoldenFacts { tests: tests.collect() }
    }
}

impl Fact for GoldenFacts {
    fn findings(self, _: &[Arc<Package>]) -> Vec<Finding> {
        Vec::new()
    }
}
