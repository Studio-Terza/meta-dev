use pipeline::Gathered;

use crate::finding::Found;
use crate::hooks::{Descent, Expanded, Hooks, Node, Nodes};
use crate::lint::style;
use crate::model::{Lifetime, Macro};

#[derive(Debug, Default)]
pub(crate) struct NamedLifetimes {
    found: Gathered<Found>,
}

impl NamedLifetimes {
    const SHORTEST: usize = 2;
    const FIX: &'static str = "name the lifetime with a word that says what it borrows from";
}

impl Hooks for NamedLifetimes {
    const READS: Nodes = Nodes::of(&[Node::Lifetime, Node::Macro]);

    fn lifetime(&mut self, parameter: Lifetime<'_>) -> Descent {
        let name = parameter.name();
        let short = name.text().read().chars().count() < NamedLifetimes::SHORTEST;
        let found = short.then(|| name.line().found(format_args!("'{}", name.text()), NamedLifetimes::FIX));
        self.found.gathering(Vec::from_iter(found));
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Statements
    }
}

style!(NamedLifetimes, "lifetimes are named with a word, never a letter");
