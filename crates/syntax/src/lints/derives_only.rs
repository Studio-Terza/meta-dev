use pipeline::Gathered;

use crate::finding::Found;
use crate::hooks::{Descent, Expanded, Hooks, Node, Nodes};
use crate::known::Role;
use crate::lint::style;
use crate::model::{Attribute, Function, Macro};

#[derive(Debug, Default)]
pub(crate) struct DerivesOnly {
    found: Gathered<Found>,
}

impl DerivesOnly {
    const FIX: &'static str =
        "make it a trait derive, #[proc_macro_derive], whose helper attributes carry what the macro reads";
}

impl Hooks for DerivesOnly {
    const READS: Nodes = Nodes::of(&[Node::Function, Node::Macro]);

    fn function(&mut self, function: Function<'_>) -> Descent {
        let name = function.signature().name();
        let mut known = function.attributes().iter().filter_map(Attribute::known);
        let marked = known.find(|mark| mark.role() == Some(Role::Expanding));
        let found =
            marked.map(|kind| name.line().found(format_args!("#[{kind}] fn {}", name.text()), DerivesOnly::FIX));
        self.found.gathering(Vec::from_iter(found));
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Statements
    }
}

style!(DerivesOnly, "every proc macro of ours is a trait derive, so the graph reads it as an impl edge");
