use pipeline::Gathered;

use crate::finding::Found;
use crate::hooks::{Descent, Expanded, Hooks, Node, Nodes};
use crate::lint::style;
use crate::model::{Macro, Token, TraitObject};

#[derive(Debug, Default)]
pub(crate) struct NoDyn {
    found: Gathered<Found>,
}

impl NoDyn {
    const KEYWORD: &'static str = "dyn";

    fn flagged(line: usize) -> Found {
        Found::at(line, "dyn trait object", "take a generic, return impl Trait, or list the known types in an enum")
    }
}

impl Hooks for NoDyn {
    const READS: Nodes = Nodes::of(&[Node::TraitObject, Node::Macro]);

    fn trait_object(&mut self, object: TraitObject<'_>) -> Descent {
        self.found.gathering(Vec::from_iter(object.line().map(NoDyn::flagged)));
        Descent::Into
    }

    fn macro_called(&mut self, invocation: Macro<'_>) -> Expanded {
        let written = invocation.tokens().levels().into_iter().flatten().filter_map(|token| match token {
            Token::Word(word) if word == NoDyn::KEYWORD => Some(NoDyn::flagged(word.line())),
            Token::Word(_) | Token::Mark(_) | Token::Literal(_) | Token::Group(_) => None,
        });
        self.found.gathering(written.collect());
        Expanded::Nothing
    }
}

style!(
    NoDyn,
    "no dyn: every type is known at compile time, so code takes a generic, returns impl Trait or names an enum instead of a trait object"
);
