use std::fmt;
use std::sync::Arc;

use pipeline::{Limit, Verdict};
use syn::spanned::Spanned;
use syn::{ItemMod, Macro};

use crate::finding::{Finding, Found};
use crate::gate::Gate;
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::{Fact, Lint, Reads};
use crate::source::{Place, Source};
use crate::workspace::Package;

pipeline::measured! {
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct Budget {
        lines: usize,
        test_lines: usize,
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct TestBudget {
    test_lines: usize,
    gated: usize,
}

impl Budget {
    const PERCENT_OF_LINES: usize = 18;
    const WHOLE: usize = 100;
    const FIX: &'static str = "cut test lines or test through fewer, table-driven cases";
    const LINE: usize = 1;

    fn exceeded(self) -> Option<Budget> {
        let limit = Limit::at(self.lines * Budget::PERCENT_OF_LINES);
        (limit.judged(&(self.test_lines * Budget::WHOLE)) == Verdict::Over).then_some(self)
    }
}

impl Fact for Budget {
    fn findings(self, packages: &[Arc<Package>]) -> Vec<Finding> {
        let placed = packages.first().zip(self.exceeded());
        let found = placed.map(|(package, exceeded)| {
            Found::at(Budget::LINE, exceeded, Budget::FIX).in_file(TestBudget::HEADLINE, package.manifest())
        });
        found.into_iter().collect()
    }
}

#[derive::hooked]
impl Hooks for TestBudget {
    fn item_mod(&mut self, module: &ItemMod) -> Descent {
        let skipped = Gate::of(&module.attrs).only(Gate::Skipped);
        skipped.map_or_default(|_skipped| {
            let span = module.span();
            let outermost = (self.gated == 0).then(|| span.end().line - span.start().line + 1);
            self.test_lines += outermost.unwrap_or_default();
            self.gated += 1;
        });
        Descent::Into
    }

    fn left_item_mod(&mut self, module: &ItemMod) {
        self.gated -= usize::from(Gate::of(&module.attrs) == Gate::Skipped);
    }

    fn macro_called(&mut self, _: &Macro) -> Expanded {
        Expanded::Nothing
    }
}

impl<'file> Lint<'file> for TestBudget {
    const HEADLINE: &'static str = "test budget";
    const READS: Reads = Reads::All;

    type Fact = Budget;

    fn new(_: &'file Source) -> TestBudget {
        TestBudget::default()
    }

    fn fact(self, source: &'file Source) -> Budget {
        let lines = source.text().bytes().filter(|byte| *byte == b'\n').count();
        let shipped = source.gate().only(Gate::Entered).filter(|_entered| source.place() == Place::Shipped);
        Budget { lines, test_lines: shipped.map_or(lines, |_entered| self.test_lines) }
    }
}

impl fmt::Display for Budget {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "test budget: {} of {} lines are tests, at most {}% may be",
            self.test_lines,
            self.lines,
            Budget::PERCENT_OF_LINES
        )
    }
}
