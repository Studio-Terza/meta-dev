use pipeline::Gathered;

use crate::claims::Place;
use crate::finding::{Findings, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::known::Known;
use crate::lint::{Lint, Telling};
use crate::model::{Attribute, Macro, Name, Word};
use crate::rule::Rule;
use crate::source::Source;

#[derive(Debug)]
pub(crate) struct OneBuild {
    place: Place,
    found: Gathered<Found>,
}

#[derive(strum::Display, strum::EnumMessage, Clone, Copy, Debug, PartialEq, Eq)]
enum Apart {
    #[strum(
        to_string = "code compiled only under a condition",
        message = "compile it always, so every reader sees the same code"
    )]
    Conditional,
    #[strum(
        to_string = "an item hidden from the documentation",
        message = "document it as real API, or make it private"
    )]
    Hidden,
    #[strum(
        to_string = "a module read from a path its name does not say",
        message = "place the module where its name says"
    )]
    Relocated,
    #[strum(
        to_string = "a test outside the tests directory",
        message = "move it to the package's tests directory and call the public API from there"
    )]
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
    fn apart(&self, attribute: Attribute<'_>) -> Option<Found> {
        let refused = Apart::marked(attribute).filter(|told| *told != Apart::Tested || self.place != Place::Tests);
        refused.map(|told| attribute.line().found(&told))
    }
}

impl Hooks for OneBuild {
    fn attribute(&mut self, attribute: Attribute<'_>) -> Descent {
        self.found.gathering(Vec::from_iter(self.apart(attribute)));
        Descent::Over
    }

    fn macro_called(&mut self, invocation: Macro<'_>) -> Expanded {
        let known = invocation.path().single().and_then(Name::known).and_then(Apart::of);
        let conditional = known.filter(|told| *told == Apart::Conditional);
        let called = conditional.map(|told| invocation.line().found(&told));
        let written = invocation.tokens().attributed(|attribute| self.apart(attribute));
        self.found.gathering(called.into_iter().chain(written).collect());
        Expanded::Nothing
    }
}

impl<'file> Lint<'file> for OneBuild {
    fn new(source: &'file Source) -> OneBuild {
        OneBuild { place: source.place(), found: Gathered::default() }
    }
}

impl<'file> Telling<'file> for OneBuild {
    type Fact = Findings;

    fn fact(self, source: &'file Source) -> Findings {
        source.flagged(Rule::OneBuild, self.found)
    }
}
