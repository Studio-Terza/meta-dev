use syn::visit::{self, Visit};
use syn::{Macro, TypeTraitObject};

use crate::braces::Braces;
use crate::lints::{Lint, Search};

#[derive(Debug)]
pub(crate) struct NoDyn;

impl Lint for NoDyn {
    const HEADLINE: &'static str = "no dyn: every type is known at compile time, so code takes a generic, returns impl Trait or names an enum instead of a trait object";
}

impl<'ast> Visit<'ast> for Search<'_, NoDyn> {
    fn visit_type_trait_object(&mut self, object: &'ast TypeTraitObject) {
        self.note(&object.dyn_token, "a dyn trait object");
        visit::visit_type_trait_object(self, object);
    }

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        Braces::walk(invocation, self);
    }
}
