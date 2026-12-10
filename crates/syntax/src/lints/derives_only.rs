use pipeline::Gathered;

use crate::finding::Found;
use crate::hooks::{Descent, Expanded, reads};
use crate::lint::style;
use crate::model::{Function, Macro};

#[derive(Debug, Default)]
pub(crate) struct DerivesOnly {
    found: Gathered<Found>,
}

impl DerivesOnly {
    const UNDERIVED: [&'static str; 2] = ["proc_macro", "proc_macro_attribute"];
    const FIX: &'static str =
        "make it a trait derive, #[proc_macro_derive], whose helper attributes carry what the macro reads";
}

reads! {
    impl Hooks for DerivesOnly {
        fn function(&mut self, function: Function<'_>) -> Descent {
            let name = function.signature().name();
            let attributes = function.attributes();
            let marked = DerivesOnly::UNDERIVED.into_iter().find(|kind| attributes.named(kind).next().is_some());
            let found = marked
                .map(|kind| Found::at(name.line(), format_args!("#[{kind}] fn {}", name.text()), DerivesOnly::FIX));
            self.found.gathering(Vec::from_iter(found));
            Descent::Into
        }

        fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
            Expanded::Statements
        }
    }
}

style!(DerivesOnly, "every proc macro of ours is a trait derive, so the graph reads it as an impl edge");
