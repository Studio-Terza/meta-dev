use syn::visit::Visit;
use syn::{Field, Macro, Visibility};

use crate::braces::Braces;
use crate::lints::{Lint, Search};

#[derive(Debug)]
pub(crate) struct PrivateFields;

impl Lint for PrivateFields {
    const HEADLINE: &'static str =
        "every field is private: build the type from whole values, and give it the work its readers did with the field";
}

impl<'ast> Visit<'ast> for Search<'_, PrivateFields> {
    fn visit_field(&mut self, field: &'ast Field) {
        let open = Some(&field.vis).filter(|seen| !matches!(seen, Visibility::Inherited));
        self.note(open, "a field that is not private");
    }

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        Braces::walk(invocation, self);
    }
}
