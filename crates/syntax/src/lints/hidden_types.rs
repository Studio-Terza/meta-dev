use syn::ItemType;
use syn::visit::Visit;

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
}
