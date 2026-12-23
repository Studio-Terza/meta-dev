use pipeline::Gathered;

use crate::finding::Found;
use crate::hooks::{Descent, Expanded, Hooks};
use crate::known::{Known, Role};
use crate::lint::style;
use crate::model::{Attribute, Function, Macro};
use crate::named::Named;

#[derive(Debug, Default)]
pub(crate) struct DerivesOnly {
    found: Gathered<Found>,
}

#[derive(strum::Display, strum::EnumMessage, Clone, Debug)]
enum Unread {
    #[strum(
        to_string = "#[{kind}] fn {name}",
        message = "make it a trait derive, #[proc_macro_derive], whose helper attributes carry what the macro reads"
    )]
    Expanding { kind: Known, name: Named },
}

impl Hooks for DerivesOnly {
    fn function(&mut self, function: Function<'_>) -> Descent {
        let name = function.signature().name();
        let mut known = function.attributes().iter().filter_map(Attribute::known);
        let marked = known.find(|mark| mark.role() == Some(Role::Expanding));
        let found = marked.map(|kind| name.line().found(&Unread::Expanding { kind, name: name.text() }));
        self.found.gathering(Vec::from_iter(found));
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Statements
    }
}

style!(DerivesOnly);
