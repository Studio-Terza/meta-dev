use pipeline::Measure;

use crate::finding::{Findings, Found};
use crate::headline::Headline;
use crate::hooks::{Descent, Expanded, Hooks, Node};
use crate::lint::{Lint, Telling};
use crate::model::{Alias, Macro};
use crate::source::Source;

#[derive(Debug, Default)]
pub(crate) struct HiddenTypes {
    found: Vec<Found>,
}

impl Hooks for HiddenTypes {
    const READS: &'static [Node] = &[Node::Alias];

    fn alias(&mut self, alias: Alias<'_>) -> Descent {
        let name = alias.name();
        self.found.joining(vec![Found::at(
            name.line(),
            format_args!("type {name} renames a type"),
            "name the type itself, or make the alias a newtype",
        )]);
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Statements
    }
}

impl<'file> Lint<'file> for HiddenTypes {
    const HEADLINE: Headline = Headline::HiddenTypes;

    fn new(_: &'file Source) -> HiddenTypes {
        HiddenTypes::default()
    }
}

impl<'file> Telling<'file> for HiddenTypes {
    type Fact = Findings;

    fn fact(self, source: &'file Source) -> Findings {
        source.findings(HiddenTypes::HEADLINE, self.found)
    }
}
