use pipeline::Gathered;

use crate::finding::Found;
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::style;
use crate::model::{Alias, Macro};
use crate::named::Named;

#[derive(Debug, Default)]
pub(crate) struct HiddenTypes {
    found: Gathered<Found>,
}

#[derive(strum::Display, strum::EnumMessage, Clone, Debug)]
enum Renamed {
    #[strum(to_string = "type {0} renames a type", message = "name the type itself, or make the alias a newtype")]
    Alias(Named),
}

impl Hooks for HiddenTypes {
    fn alias(&mut self, alias: Alias<'_>) -> Descent {
        let name = alias.name();
        self.found.gathering(vec![name.line().found(&Renamed::Alias(name.text()))]);
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Statements
    }
}

style!(HiddenTypes);
