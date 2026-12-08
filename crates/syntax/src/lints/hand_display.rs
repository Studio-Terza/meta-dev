use std::collections::BTreeSet;
use std::sync::Arc;

use file_ports::Location;
use pipeline::Gathered;

use crate::finding::{Finding, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::{Fact, Lint};
use crate::model::{Impl, Macro, Name, Token};
use crate::source::Source;
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) enum DisplayFact {
    Rendered { named: String, found: Finding },
    Lawful(String),
}

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct DisplayFacts(Vec<DisplayFact>);
}

#[derive(Debug)]
pub(crate) struct HandDisplay {
    shown: Arc<Location>,
    facts: Gathered<DisplayFact>,
}

impl HandDisplay {
    const RENDERER: &'static str = "Display";
    const LAWS: &'static str = "round_trips";
    const KINDS: [&'static str; 3] = ["parsed", "spelled", "read"];

    fn lawful(tokens: &[Token]) -> Vec<DisplayFact> {
        tokens
            .iter()
            .zip(tokens.iter().skip(1))
            .filter_map(|pair| match pair {
                (Token::Word(kind), Token::Word(named)) if HandDisplay::KINDS.contains(&kind.text().as_str()) => {
                    Some(DisplayFact::Lawful(named.text()))
                }
                (Token::Word(_) | Token::Mark(_) | Token::Literal(_) | Token::Group(_), _) => None,
            })
            .collect()
    }
}

impl Hooks for HandDisplay {
    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        let implemented = item.implemented().and_then(|path| path.names().next_back()).map(Name::text);
        let ty = item.ty().last().map(|segment| segment.name().text());
        let rendered = ty.filter(|_named| implemented.as_deref() == Some(HandDisplay::RENDERER));
        let found = rendered.map(|named| {
            let found = Found::at(
                item.line(),
                format_args!("hand-written Display for {named}"),
                "derive the output with serde through a port, or pair this renderer with its parser and hold the \
                 pair to its law with test_failure::round_trips! in a test",
            );
            DisplayFact::Rendered { named, found: found.in_file(HandDisplay::HEADLINE, &self.shown) }
        });
        self.facts.gathering(Vec::from_iter(found));
        Descent::Into
    }

    fn macro_called(&mut self, invocation: Macro<'_>) -> Expanded {
        let named = invocation.path().names().next_back().map(Name::text);
        let laws = named.filter(|name| name == HandDisplay::LAWS);
        self.facts.gathering(laws.map_or_default(|_laws| HandDisplay::lawful(&invocation.tokens().trees())));
        Expanded::Nothing
    }
}

impl<'file> Lint<'file> for HandDisplay {
    const HEADLINE: &'static str = "no hand-written Display except a renderer held to a round-trip law with its parser: output is serde-derived or a format that reads back";

    type Fact = DisplayFacts;

    fn new(source: &'file Source) -> HandDisplay {
        HandDisplay { shown: Arc::clone(source.shown()), facts: Gathered::default() }
    }

    fn fact(self, _: &'file Source) -> DisplayFacts {
        DisplayFacts(self.facts.into_iter().collect())
    }
}

impl Fact for DisplayFacts {
    fn findings(self, _: &[Arc<Package>]) -> Vec<Finding> {
        let lawful: BTreeSet<String> = self
            .0
            .iter()
            .filter_map(|fact| match fact {
                DisplayFact::Lawful(named) => Some(named.clone()),
                DisplayFact::Rendered { .. } => None,
            })
            .collect();
        self.0
            .into_iter()
            .filter_map(|fact| match fact {
                DisplayFact::Rendered { named, found } => (!lawful.contains(&named)).then_some(found),
                DisplayFact::Lawful(_) => None,
            })
            .collect()
    }
}
