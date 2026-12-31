use syn::visit::{self, Visit};
use syn::{ItemFn, Macro};

use crate::braces::Braces;
use crate::lints::{Lint, Search};

#[derive(Debug)]
pub(crate) struct NoMacros;

impl Lint for NoMacros {
    const HEADLINE: &'static str = "our macros are derives and attributes only; a trait or a plainer structure removes what any other would repeat";
}

impl<'ast> Visit<'ast> for Search<'_, NoMacros> {
    fn visit_item_fn(&mut self, function: &'ast ItemFn) {
        let marks = function.attrs.iter().filter(|mark| mark.path().is_ident("proc_macro"));
        self.note(marks, "a function-like proc macro");
        visit::visit_item_fn(self, function);
    }

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        self.note(invocation.path.is_ident("macro_rules").then_some(invocation), "a macro_rules! definition");
        Braces::walk(invocation, self);
    }
}
