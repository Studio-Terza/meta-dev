use pipeline::Gathered;
use variant_ports::Meaning;

use crate::claims::Place;
use crate::finding::{Findings, Found};
use crate::hooks::{Descent, Expanded, Hooks, Node, Nodes};
use crate::known::Known;
use crate::lint::{Lint, Telling};
use crate::model::{Attribute, Macro, Name, Word};
use crate::source::Source;

#[derive(Debug)]
pub(crate) struct OneBuild {
    place: Place,
    found: Gathered<Found>,
}

#[derive(strum::EnumMessage, Clone, Copy, Debug, PartialEq, Eq)]
enum Apart {
    #[strum(message = "code compiled only under a condition")]
    Conditional,
    #[strum(message = "an item hidden from the documentation")]
    Hidden,
    #[strum(message = "a module read from a path its name does not say")]
    Relocated,
    #[strum(message = "a test outside the tests directory")]
    Tested,
}

impl Apart {
    fn of(known: Known) -> Option<Apart> {
        match known {
            Known::Cfg | Known::CfgAttr => Some(Apart::Conditional),
            Known::Test | Known::Rstest | Known::TestCase => Some(Apart::Tested),
            Known::Path => Some(Apart::Relocated),
            Known::Hidden => Some(Apart::Hidden),
            _built => None,
        }
    }

    fn marked(attribute: Attribute<'_>) -> Option<Apart> {
        match attribute.known()? {
            Known::Doc => attribute.names().iter().filter_map(Word::known).find_map(Apart::of),
            known => Apart::of(known),
        }
    }
}

impl OneBuild {
    const FIX: &'static str = "keep one build that every reader sees: test the public API from the tests directory, and place each module where its name says";

    fn apart(&self, attribute: Attribute<'_>) -> Option<Found> {
        let refused = Apart::marked(attribute).filter(|told| *told != Apart::Tested || self.place != Place::Tests);
        refused.map(|told| attribute.line().found(told.meaning(), OneBuild::FIX))
    }
}

impl Hooks for OneBuild {
    const READS: Nodes = Nodes::of(&[Node::Attribute, Node::Macro]);

    fn attribute(&mut self, attribute: Attribute<'_>) -> Descent {
        self.found.gathering(Vec::from_iter(self.apart(attribute)));
        Descent::Over
    }

    fn macro_called(&mut self, invocation: Macro<'_>) -> Expanded {
        let known = invocation.path().single().and_then(Name::known).and_then(Apart::of);
        let conditional = known.filter(|told| *told == Apart::Conditional);
        let called = conditional.map(|told| invocation.line().found(told.meaning(), OneBuild::FIX));
        let written = invocation.tokens().attributed(|attribute| self.apart(attribute));
        self.found.gathering(called.into_iter().chain(written).collect());
        Expanded::Nothing
    }
}

impl<'file> Lint<'file> for OneBuild {
    const HEADLINE: &'static str =
        "the code is one build: nothing is conditional, hidden or relocated, and tests sit in the tests directory";

    fn new(source: &'file Source) -> OneBuild {
        OneBuild { place: source.place(), found: Gathered::default() }
    }
}

impl<'file> Telling<'file> for OneBuild {
    type Fact = Findings;

    fn fact(self, source: &'file Source) -> Findings {
        source.flagged(OneBuild::HEADLINE, self.found)
    }
}
