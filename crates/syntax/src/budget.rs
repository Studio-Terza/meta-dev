use std::sync::Arc;

use file_ports::Line;
use pipeline::Measure;

use crate::finding::{Findings, Found};
use crate::gate::Gate;
use crate::headline::Headline;
use crate::hooks::{Descent, Expanded, Hooks, Node};
use crate::lines::Lines;
use crate::lint::{Fact, Lint, Telling};
use crate::model::{Macro, Module};
use crate::source::{Place, Source};
use crate::workspace::Package;

pipeline::measured! {
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct Budget {
        lines: Lines,
        test_lines: Lines,
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct TestBudget {
    test_lines: Lines,
}

impl Budget {
    const FIX: &'static str = "cut test lines or test through fewer, table-driven cases";
}

impl Fact for Budget {
    fn findings(self, packages: &[Arc<Package>]) -> Findings {
        let Budget { lines, test_lines } = self;
        let placed = packages.first().zip(test_lines.crowding(lines));
        placed.map_or_default(|(package, crowding)| {
            let said =
                format_args!("{crowding} of {lines} lines are tests, at most {}% may be", Lines::PERCENT_OF_TESTS);
            package.found(TestBudget::HEADLINE, [Found::at(Line::FIRST, said, Budget::FIX)])
        })
    }
}

impl Hooks for TestBudget {
    const READS: &'static [Node] = &[Node::Module];

    fn module(&mut self, module: Module<'_>) -> Descent {
        let skipped = module.attributes().gate().only(Gate::Skipped);
        skipped.map_or(Descent::Into, |_skipped| {
            self.test_lines.joining(module.lines());
            Descent::Over
        })
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Nothing
    }
}

impl<'file> Lint<'file> for TestBudget {
    const HEADLINE: Headline = Headline::TestBudget;

    fn new(_: &'file Source) -> TestBudget {
        TestBudget::default()
    }
}

impl<'file> Telling<'file> for TestBudget {
    type Fact = Budget;

    fn fact(self, source: &'file Source) -> Budget {
        let lines = source.lines();
        let shipped = source.gate().only(Gate::Entered).filter(|_entered| source.place() == Place::Shipped);
        Budget { lines, test_lines: shipped.map_or(lines, |_entered| self.test_lines) }
    }
}
