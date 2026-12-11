use pipeline::Gathered;

use crate::finding::Found;
use crate::hooks::{Descent, Expanded, Hooks, Node, Nodes};
use crate::lint::style;
use crate::model::{Function, Held, Macro, Name};

#[derive(Debug, Default)]
pub(crate) struct NoFreeFns {
    found: Gathered<Found>,
}

impl NoFreeFns {
    const REQUIRED_FREE: [&'static str; 4] = ["test", "proc_macro", "proc_macro_derive", "proc_macro_attribute"];
    const FIX: &'static str = "make it an associated function or a method";

    fn stray(function: Function<'_>) -> Option<Name<'_>> {
        let name = (function.held() == Held::Free).then_some(function.signature().name());
        let required = function
            .attributes()
            .iter()
            .filter_map(|attribute| attribute.path().names().next_back())
            .find(|mark| NoFreeFns::REQUIRED_FREE.iter().any(|known| mark == known));
        name.filter(|stray| *stray != "main" && required.is_none())
    }
}

impl Hooks for NoFreeFns {
    const READS: Nodes = Nodes::of(&[Node::Function, Node::Macro]);

    fn function(&mut self, function: Function<'_>) -> Descent {
        let found = NoFreeFns::stray(function)
            .map(|stray| Found::at(stray.line(), format_args!("fn {}", stray.text()), NoFreeFns::FIX));
        self.found.gathering(Vec::from_iter(found));
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Statements
    }
}

style!(NoFreeFns, "free functions are not allowed; make them associated functions or methods");
