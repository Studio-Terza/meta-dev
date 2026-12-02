use std::path::{Component, Path};

use syn::{Attribute, Expr, ExprLit, Lit, Macro};

use crate::finding::{Findings, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::{Lint, Reads};
use crate::source::{Place, Source};

#[derive(Debug)]
pub(crate) struct TestPaths {
    place: Place,
    found: Vec<Found>,
}

impl TestPaths {
    const FIX: &'static str =
        "a test reads only its own crate: move a check of the repository to the CI job that owns it, or read a fixture";

    fn climbed(written: &str) -> Option<isize> {
        let depths = Path::new(written).components().scan(0_isize, |depth, step| {
            *depth += match step {
                Component::ParentDir => -1,
                Component::Normal(_) => 1,
                Component::CurDir | Component::RootDir | Component::Prefix(_) => 0,
            };
            Some(*depth)
        });
        depths.min().filter(|lowest| *lowest < 0)
    }
}

impl Hooks for TestPaths {
    fn expr(&mut self, expr: &Expr) -> Descent {
        let written = match expr {
            Expr::Lit(ExprLit { lit: Lit::Str(text), .. }) => Some(text),
            _ => None,
        };
        let tested = written.filter(|_| self.place == Place::Tests);
        let climbing = tested.filter(|text| TestPaths::climbed(&text.value()).is_some());
        self.found.extend(climbing.map(|text| {
            Found::spanned(text.span(), format_args!("test path {:?} leaves its crate", text.value()), TestPaths::FIX)
        }));
        Descent::Into
    }

    fn attribute(&mut self, _: &Attribute) -> Descent {
        Descent::Over
    }

    fn macro_called(&mut self, _: &Macro) -> Expanded {
        Expanded::Surface
    }
}

impl<'file> Lint<'file> for TestPaths {
    const HEADLINE: &'static str = "no test reads the workspace: a test path never climbs out of its crate";
    const READS: Reads = Reads::All;

    type Fact = Findings;

    fn new(source: &'file Source) -> TestPaths {
        TestPaths { place: source.place(), found: Vec::new() }
    }

    fn fact(self, source: &'file Source) -> Findings {
        Findings::found(TestPaths::HEADLINE, source.shown(), self.found)
    }
}
