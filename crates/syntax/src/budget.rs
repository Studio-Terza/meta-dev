use std::sync::Arc;

use pipeline::{Limit, Verdict};

use crate::claims::Place;
use crate::finding::{Findings, Line};
use crate::gate::Gate;
use crate::hooks::{Descent, Expanded, Hooks, Node, Nodes};
use crate::lint::{Fact, Lint, Telling};
use crate::model::{Macro, Module};
use crate::source::Source;
use crate::workspace::Package;

#[derive(newtype_derive::Measure, Clone, Copy, Debug, Default)]
pub(crate) struct Budget {
    lines: usize,
    test_lines: usize,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct TestBudget {
    test_lines: usize,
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
    fn findings(self, packages: &[Arc<Package>]) -> Findings {
        let placed = packages.first().zip(self.exceeded());
        let found = placed.map(|(package, exceeded)| {
            let Budget { lines, test_lines } = exceeded;
            let said =
                format_args!("{test_lines} of {lines} lines are tests, at most {}% may be", Budget::PERCENT_OF_LINES);
            package.flagged(TestBudget::HEADLINE, Line::new(Budget::LINE).found(said, Budget::FIX))
        });
        found.into_iter().collect()
    }
}

impl Hooks for TestBudget {
    const READS: Nodes = Nodes::of(&[Node::Module, Node::Macro]);

    fn module(&mut self, module: Module<'_>) -> Descent {
        let skipped = module.attributes().gate().only(Gate::Skipped);
        skipped.map_or(Descent::Into, |_skipped| {
            self.test_lines += module.lines();
            Descent::Over
        })
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Nothing
    }
}

impl<'file> Lint<'file> for TestBudget {
    const HEADLINE: &'static str = "test budget";

    fn new(_: &'file Source) -> TestBudget {
        TestBudget::default()
    }
}

impl<'file> Telling<'file> for TestBudget {
    type Fact = Budget;

    fn fact(self, source: &'file Source) -> Budget {
        let lines = source.text().bytes().filter(|byte| *byte == b'\n').count();
        let entered = source.opened().standing().gate.only(Gate::Entered);
        let shipped = entered.filter(|_entered| source.place() == Place::Shipped);
        Budget { lines, test_lines: shipped.map_or(lines, |_entered| self.test_lines) }
    }
}
