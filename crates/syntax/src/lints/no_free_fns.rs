use pipeline::Gathered;

use crate::finding::Found;
use crate::hooks::{Descent, Expanded, Hooks};
use crate::known::{Known, Role};
use crate::lint::style;
use crate::model::{Attribute, Function, Held, Macro, Name};
use crate::named::Named;

#[derive(Debug, Default)]
pub(crate) struct NoFreeFns {
    found: Gathered<Found>,
}

#[derive(strum::Display, strum::EnumMessage, Clone, Debug)]
enum Free {
    #[strum(to_string = "fn {0}", message = "make it an associated function or a method")]
    Function(Named),
}

impl NoFreeFns {
    fn stray(function: Function<'_>) -> Option<Name<'_>> {
        let name = (function.held() == Held::Free).then_some(function.signature().name());
        let mut marks = function.attributes().iter().filter_map(Attribute::known);
        let required =
            marks.find(|mark| *mark == Known::Test || matches!(mark.role(), Some(Role::Expanding | Role::Deriving)));
        let entry = name.and_then(Name::known).filter(|known| *known == Known::Main);
        name.filter(|_stray| required.or(entry).is_none())
    }
}

impl Hooks for NoFreeFns {
    fn function(&mut self, function: Function<'_>) -> Descent {
        let found = NoFreeFns::stray(function).map(|stray| stray.line().found(&Free::Function(stray.text())));
        self.found.gathering(Vec::from_iter(found));
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Statements
    }
}

style!(NoFreeFns);
