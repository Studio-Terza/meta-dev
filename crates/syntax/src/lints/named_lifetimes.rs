use crate::finding::Found;
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::style;
use crate::model::{Lifetime, Macro};

#[derive(Debug, Default)]
pub(crate) struct NamedLifetimes {
    found: Vec<Found>,
}

impl NamedLifetimes {
    const SHORTEST: usize = 2;
    const FIX: &'static str = "name the lifetime with a word that says what it borrows from";
}

#[derive::hooked]
impl Hooks for NamedLifetimes {
    fn lifetime(&mut self, parameter: Lifetime<'_>) -> Descent {
        let name = parameter.name();
        let short = name.text().chars().count() < NamedLifetimes::SHORTEST;
        self.found.extend(short.then(|| Found::at(name.line(), format_args!("'{}", name.text()), NamedLifetimes::FIX)));
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Statements
    }
}

style!(NamedLifetimes, Every, "lifetimes are named with a word, never a letter");
