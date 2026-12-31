use syn::visit::{self, Visit};
use syn::{Macro, TypeTraitObject};

use crate::braces::Braces;
use crate::lint::lint;

lint!(
    NoDyn,
    "no dyn: every type is known at compile time, so code takes a generic, returns impl Trait or names an enum instead of a trait object"
);

impl<'ast> Visit<'ast> for NoDyn<'_> {
    fn visit_type_trait_object(&mut self, object: &'ast TypeTraitObject) {
        self.note(&object.dyn_token, "a dyn trait object");
        visit::visit_type_trait_object(self, object);
    }

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        Braces::walk(invocation, self);
    }
}
