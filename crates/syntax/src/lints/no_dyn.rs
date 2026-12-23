use pipeline::Gathered;

use crate::finding::{Found, Line};
use crate::hooks::{Descent, Expanded, Hooks, Node, Nodes};
use crate::lint::style;
use crate::model::{Macro, TraitObject};

#[derive(Debug, Default)]
pub(crate) struct NoDyn {
    found: Gathered<Found>,
}

impl NoDyn {
    fn flagged(line: Line) -> Found {
        line.found("dyn trait object", "take a generic, return impl Trait, or list the known types in an enum")
    }
}

impl Hooks for NoDyn {
    const READS: Nodes = Nodes::of(&[Node::TraitObject, Node::Macro]);

    fn trait_object(&mut self, object: TraitObject<'_>) -> Descent {
        self.found.gathering(Vec::from_iter(object.line().map(NoDyn::flagged)));
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Statements
    }
}

style!(
    NoDyn,
    "no dyn: every type is known at compile time, so code takes a generic, returns impl Trait or names an enum instead of a trait object"
);
