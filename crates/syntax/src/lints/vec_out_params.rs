use syn::visit::{self, Visit};
use syn::{FnArg, ItemImpl, Macro, PatType, Signature, Type};

use crate::braces::Braces;
use crate::lints::{Lint, Search};
use crate::typed::Typed;

#[derive(Debug)]
pub(crate) struct VecOutParams;

impl Lint for VecOutParams {
    const HEADLINE: &'static str =
        "a &mut Vec parameter lets any caller push without the checks; give the collection a type that owns its rules";
}

impl VecOutParams {
    fn out(taken: &PatType) -> Option<&PatType> {
        let Type::Reference(reference) = Typed::peeled(&taken.ty) else { return None };
        reference.mutability?;
        Typed::last(&reference.elem).filter(|last| last.ident == "Vec").map(|_| taken)
    }
}

impl<'ast> Visit<'ast> for Search<'_, VecOutParams> {
    fn visit_signature(&mut self, signature: &'ast Signature) {
        let out = signature.inputs.iter().filter_map(|taken| match taken {
            FnArg::Typed(typed) => VecOutParams::out(typed),
            FnArg::Receiver(_) => None,
        });
        self.note(out, format_args!("fn {}", signature.ident));
    }

    fn visit_item_impl(&mut self, block: &'ast ItemImpl) {
        match block.trait_ {
            Some(_) => {}
            None => visit::visit_item_impl(self, block),
        }
    }

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        Braces::walk(invocation, self);
    }
}
