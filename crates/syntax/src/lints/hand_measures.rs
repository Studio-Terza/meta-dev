use pipeline::Measure;

use crate::finding::{Findings, Found};
use crate::headline::Headline;
use crate::hooks::{Descent, Hooks, Node};
use crate::lint::{Lint, Telling};
use crate::model::Impl;
use crate::source::Source;

#[derive(Debug)]
pub(crate) struct HandMeasures<'file> {
    found: Vec<Found>,
    source: &'file Source,
}

impl HandMeasures<'_> {
    const TRAIT: &'static str = "Measure";
    const HOME: &'static str = "pipeline";
}

impl Hooks for HandMeasures<'_> {
    const READS: &'static [Node] = &[Node::Impl];

    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        let measured = item.implemented().and_then(|path| path.names().next_back());
        let hand = measured
            .filter(|last| *last == HandMeasures::TRAIT)
            .filter(|_| self.source.packaged(HandMeasures::HOME).is_none());
        let found = hand.map(|last| {
            Found::at(
                last.line(),
                "hand-written impl Measure",
                "declare it in pipeline::measured!; only pipeline joins std types by hand",
            )
        });
        self.found.joining(Vec::from_iter(found));
        Descent::Into
    }
}

impl<'file> Lint<'file> for HandMeasures<'file> {
    const HEADLINE: Headline = Headline::HandMeasures;

    fn new(source: &'file Source) -> HandMeasures<'file> {
        HandMeasures { found: Vec::new(), source }
    }
}

impl<'file> Telling<'file> for HandMeasures<'file> {
    type Fact = Findings;

    fn fact(self, source: &'file Source) -> Findings {
        source.findings(HandMeasures::HEADLINE, self.found)
    }
}
