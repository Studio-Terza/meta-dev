use pipeline::Gathered;

use crate::finding::{Findings, Found};
use crate::hooks::{Descent, Expanded, Hooks, Node, Nodes};
use crate::lint::{Lint, Telling};
use crate::model::{Alias, Macro};
use crate::source::Source;

#[derive(Debug, Default)]
pub(crate) struct HiddenTypes {
    found: Gathered<Found>,
}

impl Hooks for HiddenTypes {
    const READS: Nodes = Nodes::of(&[Node::Alias, Node::Macro]);

    fn alias(&mut self, alias: Alias<'_>) -> Descent {
        let name = alias.name();
        self.found.gathering(vec![name.line().found(
            format_args!("type {} renames a type", name.text()),
            "name the type itself, or make the alias a newtype",
        )]);
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Statements
    }
}

impl<'file> Lint<'file> for HiddenTypes {
    const HEADLINE: &'static str = "no hidden types: a type stays in the compiler's view, never renamed by an alias; erasing to Any and \
         carrying untyped data are banned paths in clippy.toml";

    fn new(_: &'file Source) -> HiddenTypes {
        HiddenTypes::default()
    }
}

impl<'file> Telling<'file> for HiddenTypes {
    type Fact = Findings;

    fn fact(self, source: &'file Source) -> Findings {
        source.flagged(HiddenTypes::HEADLINE, self.found)
    }
}
