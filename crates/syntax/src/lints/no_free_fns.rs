use pipeline::Gathered;

use crate::finding::Found;
use crate::hooks::{Descent, Expanded, Hooks, Node, Nodes};
use crate::known::{Known, Role};
use crate::lint::style;
use crate::model::{Attribute, Function, Held, Macro, Name};

#[derive(Debug, Default)]
pub(crate) struct NoFreeFns {
    found: Gathered<Found>,
}

impl NoFreeFns {
    const FIX: &'static str = "make it an associated function or a method";

    fn stray(function: Function<'_>) -> Option<Name<'_>> {
        let name = (function.held() == Held::Free).then_some(function.signature().name());
        let mut marks = function.attributes().iter().filter_map(Attribute::known);
        let required =
            marks.find(|mark| *mark == Known::Test || matches!(mark.role(), Some(Role::Expanding | Role::Deriving)));
        let entry = name.and_then(Name::known).and_then(|known| known.only(Known::Main));
        name.filter(|_stray| required.or(entry).is_none())
    }
}

impl Hooks for NoFreeFns {
    const READS: Nodes = Nodes::of(&[Node::Function, Node::Macro]);

    fn function(&mut self, function: Function<'_>) -> Descent {
        let found = NoFreeFns::stray(function)
            .map(|stray| stray.line().found(format_args!("fn {}", stray.text()), NoFreeFns::FIX));
        self.found.gathering(Vec::from_iter(found));
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Statements
    }
}

style!(NoFreeFns, "free functions are not allowed; make them associated functions or methods");
