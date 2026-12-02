use proc_macro2::Ident;
use syn::{ItemFn, Macro};

use crate::finding::Found;
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::style;

#[derive(Debug, Default)]
pub(crate) struct NoFreeFns {
    found: Vec<Found>,
}

impl NoFreeFns {
    const REQUIRED_FREE: [&'static str; 4] = ["test", "proc_macro", "proc_macro_derive", "proc_macro_attribute"];
    const FIX: &'static str = "make it an associated function or a method";

    fn required(function: &ItemFn) -> Option<&Ident> {
        let main = Some(&function.sig.ident).filter(|name| *name == "main");
        main.or_else(|| {
            function
                .attrs
                .iter()
                .filter_map(|attribute| attribute.path().segments.last())
                .find(|segment| NoFreeFns::REQUIRED_FREE.iter().any(|required| segment.ident == required))
                .map(|segment| &segment.ident)
        })
    }
}

#[derive::hooked]
impl Hooks for NoFreeFns {
    fn item_fn(&mut self, function: &ItemFn) -> Descent {
        let name = &function.sig.ident;
        let free = match NoFreeFns::required(function) {
            Some(_required) => None,
            None => Some(name),
        };
        self.found.extend(free.map(|stray| Found::spanned(stray.span(), format_args!("fn {stray}"), NoFreeFns::FIX)));
        Descent::Into
    }

    fn macro_called(&mut self, _: &Macro) -> Expanded {
        Expanded::Statements
    }
}

style!(NoFreeFns, Every, "free functions are not allowed; make them associated functions or methods");
