use syn::visit::Visit;
use syn::{ItemType, Macro};

use crate::braces::Braces;
use crate::lints::{Lint, Search};

#[derive(Debug)]
pub(crate) struct HiddenTypes;

impl Lint for HiddenTypes {
    const HEADLINE: &'static str = "no hidden types: name the type itself, or make the alias a newtype";
}

impl<'ast> Visit<'ast> for Search<'_, HiddenTypes> {
    fn visit_item_type(&mut self, alias: &'ast ItemType) {
        self.note([&alias.ident], format_args!("type {} renames a type", alias.ident));
    }

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        Braces::walk(invocation, self);
    }
}
