use pipeline::Gathered;

use crate::finding::Found;
use crate::hooks::{Descent, Expanded, Hooks, Node, Nodes};
use crate::lint::style;
use crate::model::{Field, Macro, Visibility};

#[derive(Debug, Default)]
pub(crate) struct PrivateFields {
    found: Gathered<Found>,
}

impl PrivateFields {
    const FIX: &'static str =
        "keep it private: build the type from whole values, and give it the work its readers did with the field";
}

impl Hooks for PrivateFields {
    const READS: Nodes = Nodes::of(&[Node::Field, Node::Macro]);

    fn field(&mut self, field: Field<'_>) -> Descent {
        let opened = match field.visibility() {
            Visibility::Public(line) | Visibility::Restricted(line) => Some(line),
            Visibility::Private => None,
        };
        self.found.gathering(Vec::from_iter(
            opened.map(|line| Found::at(line, "field that is not private", PrivateFields::FIX)),
        ));
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Statements
    }
}

style!(PrivateFields, "every field is private: only the type that holds a field reads it or fills it in");
