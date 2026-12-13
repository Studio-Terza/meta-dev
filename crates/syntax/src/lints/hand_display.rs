use std::collections::BTreeSet;
use std::slice;
use std::sync::Arc;

use pipeline::Gathered;

use crate::afforded::Afforded;
use crate::claims::{Anchor, Claim, Claims, Item, Kind, Relation};
use crate::finding::Finding;
use crate::foreign::Foreign;
use crate::hooks::{Descent, Expanded, Hooks, Node, Nodes};
use crate::lint::{Graph, Lint};
use crate::model::{Impl, Macro, Name, Token};
use crate::resolved::{Resolved, Row};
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
    within: Vec<String>,
    facts: Gathered<DisplayFact>,
}

impl HandDisplay {
    const LAWS: &'static str = "round_trips";
    const KINDS: [&'static str; 3] = ["parsed", "spelled", "read"];

    fn found(resolved: &Resolved, row: &Row) -> Finding {
        let found = row.line.found(
            format_args!("hand-written Display for {}", resolved.item(row.subject).shown()),
            "derive the output with serde through a port, or pair this renderer with its parser and hold the pair \
             to its law with test_failure::round_trips! in a test",
        );
        found.in_file(HandDisplay::HEADLINE, &resolved.filing(row.file).path)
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
    const READS: Nodes = Nodes::of(&[Node::Impl, Node::Macro]);

    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        let claimed = Claim::implemented(item, &self.krate, &self.within);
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

    fn new(source: &'file Source) -> HandDisplay {
        let within = source.module().names().to_vec();
        HandDisplay { krate: source.package().crate_name(), within, facts: Gathered::default() }
    }
}

impl<'file> Graph<'file> for HandDisplay {
    fn judged(afforded: &Afforded<'_>, _: &[Arc<Package>]) -> Vec<Finding> {
        HandDisplay::judging(afforded.resolved())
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
    fn judging(resolved: &Resolved) -> Vec<Finding> {
        let lawful = resolved.stated(Relation::Holds);
        let holds = lawful
            .filter(|row| resolved.item(row.object).named(HandDisplay::LAWS).is_some())
            .map(|row| resolved.item(row.subject).shown());
        let held: BTreeSet<&str> = holds.collect();
        let rendered = resolved.stated(Relation::Implements(Anchor::Known));
        let shown = rendered.filter(|row| Foreign::Display.resolved(resolved.item(row.object)).is_some());
        let written = shown
            .filter(|row| !held.contains(resolved.item(row.subject).shown()))
            .map(|row| HandDisplay::found(resolved, row));
        written.collect()
    }
}
