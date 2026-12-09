use std::collections::BTreeSet;
use std::slice;
use std::sync::Arc;

use newtype::Wrapping;
use pipeline::Gathered;

use crate::claims::{Claim, Claimed, Claims, Filed, Item, Kind, Relation};
use crate::finding::{Finding, Findings, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::Lint;
use crate::model::{Impl, Macro, Name, Token};
use crate::source::Source;
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) enum DisplayFact {
    Rendered(Claim),
    Lawful(String),
}

#[derive(Debug)]
pub(crate) struct HandDisplay {
    krate: String,
    facts: Gathered<DisplayFact>,
}

impl HandDisplay {
    const RENDERER: &'static str = "Display";
    const LAWS: &'static str = "round_trips";
    const KINDS: [&'static str; 3] = ["parsed", "spelled", "read"];

    fn marked<'held>(claim: &'held Claim, mark: &str) -> Option<&'held Item> {
        claim.object.named(mark)
    }

    fn found(filed: &Filed<'_>, claim: &Claim) -> Finding {
        let shown = filed.shown();
        let found = Found::at(
            *claim.line.inner(),
            format_args!("hand-written Display for {}", claim.subject.shown()),
            "derive the output with serde through a port, or pair this renderer with its parser and hold the pair \
             to its law with test_failure::round_trips! in a test",
        );
        found.in_file(HandDisplay::HEADLINE, &shown)
    }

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
        let claimed = Claim::implemented(item, &self.krate);
        self.facts.gathering(Vec::from_iter(claimed.map(DisplayFact::Rendered)));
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

    type Fact = Findings;

    fn new(source: &'file Source) -> HandDisplay {
        HandDisplay { krate: source.package().crate_name(), facts: Gathered::default() }
    }

    fn fact(self, _: &'file Source) -> Findings {
        Findings::default()
    }

    fn judged(claimed: &Claimed, _: &[Arc<Package>]) -> Vec<Finding> {
        HandDisplay::judging(claimed)
    }

    fn claimed(&self, source: &'file Source) -> Claims {
        let krate = source.package().crate_name();
        let held = self.facts.iter().map(|fact| match fact {
            DisplayFact::Rendered(claim) => claim.clone(),
            DisplayFact::Lawful(named) => {
                let lawful = Item::of(Kind::Macro, &krate, &[HandDisplay::LAWS.to_owned()]);
                Claim::new(Item::of(Kind::Type, &krate, slice::from_ref(named)), Relation::Holds, lawful, 0)
            }
        });
        Claims::of(held)
    }
}

impl HandDisplay {
    fn judging(claimed: &Claimed) -> Vec<Finding> {
        let named = |claim: &Claim| claim.subject.shown().to_owned();
        let holds = claimed.files().flat_map(|filed| {
            let lawful = filed.claims.stated(Relation::Holds);
            lawful
                .filter(|claim| HandDisplay::marked(claim, HandDisplay::LAWS).is_some())
                .map(named)
                .collect::<Vec<_>>()
        });
        let held: BTreeSet<String> = holds.collect();
        let written: Vec<Finding> = claimed
            .files()
            .flat_map(|filed| {
                let rendered = filed.claims.stated(Relation::Implements);
                let shown = rendered.filter(|claim| HandDisplay::marked(claim, HandDisplay::RENDERER).is_some());
                shown
                    .filter(|claim| !held.contains(&named(claim)))
                    .map(|claim| HandDisplay::found(&filed, claim))
                    .collect::<Vec<Finding>>()
            })
            .collect();
        written
    }
}
