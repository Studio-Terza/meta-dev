use pipeline::Gathered;

use crate::finding::Found;
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::style;
use crate::model::{Lifetime, Macro};
use crate::named::Named;

#[derive(Debug, Default)]
pub(crate) struct NamedLifetimes {
    found: Gathered<Found>,
}

#[derive(strum::Display, strum::EnumMessage, Clone, Debug)]
enum Unnamed {
    #[strum(to_string = "'{0}", message = "name the lifetime with a word that says what it borrows from")]
    Letter(Named),
}

impl Hooks for NamedLifetimes {
    fn lifetime(&mut self, parameter: Lifetime<'_>) -> Descent {
        let name = parameter.name();
        let letter = Some(name.text()).filter(|text| text.read().chars().nth(1).is_none());
        self.found.gathering(Vec::from_iter(letter.map(|text| name.line().found(&Unnamed::Letter(text)))));
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Statements
    }
}

style!(NamedLifetimes);
