use syn::visit::Visit;
use syn::{ItemType, Macro};

use crate::braces::Braces;
use crate::lint::lint;

lint!(HiddenTypes, "no hidden types: name the type itself, or make the alias a newtype");

impl<'ast> Visit<'ast> for HiddenTypes<'_> {
    fn visit_item_type(&mut self, alias: &'ast ItemType) {
        self.note([&alias.ident], format_args!("type {} renames a type", alias.ident));
    }

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        Braces::walk(invocation, self);
    }
}
