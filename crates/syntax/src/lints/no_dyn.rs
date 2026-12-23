use pipeline::Gathered;

use crate::finding::Found;
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::style;
use crate::model::{Macro, TraitObject};

#[derive(Debug, Default)]
pub(crate) struct NoDyn {
    found: Gathered<Found>,
}

#[derive(strum::Display, strum::EnumMessage, Clone, Copy, Debug)]
enum Erased {
    #[strum(
        to_string = "dyn trait object",
        message = "take a generic, return impl Trait, or list the known types in an enum"
    )]
    Object,
}

impl Hooks for NoDyn {
    fn trait_object(&mut self, object: TraitObject<'_>) -> Descent {
        self.found.gathering(Vec::from_iter(object.line().map(|line| line.found(&Erased::Object))));
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Statements
    }
}

style!(NoDyn);
