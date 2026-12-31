use syn::visit::{self, Visit};
use syn::{ItemFn, Macro};

use crate::braces::Braces;
use crate::lints::{Lint, Search};

#[derive(Debug)]
pub(crate) struct NoFreeFns;

impl Lint for NoFreeFns {
    const HEADLINE: &'static str = "free functions are not allowed; make them associated functions or methods";
}

impl NoFreeFns {
    const CALLED_BY_NAME: [&'static str; 4] = ["main", "test", "proc_macro_derive", "proc_macro_attribute"];
}

impl<'ast> Visit<'ast> for Search<'_, NoFreeFns> {
    fn visit_item_fn(&mut self, function: &'ast ItemFn) {
        let name = &function.sig.ident;
        let marks = function.attrs.iter().filter_map(|mark| mark.path().segments.last()).map(|last| &last.ident);
        let called = marks.chain([name]).any(|word| NoFreeFns::CALLED_BY_NAME.iter().any(|known| word == known));
        self.note((!called).then_some(name), format_args!("fn {name}"));
        visit::visit_item_fn(self, function);
    }

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        Braces::walk(invocation, self);
    }
}
