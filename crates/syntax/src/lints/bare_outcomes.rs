use syn::punctuated::Punctuated;
use syn::visit::{self, Visit};
use syn::{Expr, ExprCall, ExprMethodCall, Ident, ImplItem, ItemFn, ItemImpl, Macro, ReturnType, Signature, Token};
use syn::{TraitItemFn, Type, TypePath};

use crate::braces::Braces;
use crate::file::Place;
use crate::lints::{Lint, Search};
use crate::typed::Typed;

#[derive(Debug)]
pub(crate) struct BareOutcomes;

impl Lint for BareOutcomes {
    const HEADLINE: &'static str =
        "a function returns what it found or made, never a bare outcome: no bool, no Result<(), E>, no Option<()>";
}

impl BareOutcomes {
    const RETURNED: &'static str = "returns a bare outcome; return what the check established or the effect did";
    const WITNESS: &'static str = "an Option<()> is a bool in disguise; carry the thing that was found";
    const FORGED: &'static str = "a test's exit code comes only from a check: Passed::equal, always or all";

    fn returning(signature: &Signature) -> Option<&Ident> {
        let ReturnType::Type(_, output) = &signature.output else { return None };
        let bare = match Typed::peeled(output) {
            Type::Path(path) => path.path.is_ident("bool"),
            Type::Tuple(tuple) => tuple.elems.is_empty(),
            _ => false,
        };
        bare.then_some(&signature.ident)
    }

    fn unit(arguments: &Punctuated<Expr, Token![,]>) -> Option<&Expr> {
        arguments.first().filter(|only| matches!(only, Expr::Tuple(tuple) if tuple.elems.is_empty()))
    }

    fn code(value: &Expr) -> Option<&Expr> {
        let made = match value {
            Expr::Call(call) => &call.func,
            _ => value,
        };
        let Expr::Path(path) = made else { return None };
        path.path.segments.iter().rev().nth(1).filter(|owner| owner.ident == "ExitCode").map(|_| value)
    }
}

impl<'ast> Visit<'ast> for Search<'_, BareOutcomes> {
    fn visit_item_fn(&mut self, function: &'ast ItemFn) {
        self.note(BareOutcomes::returning(&function.sig), BareOutcomes::RETURNED);
        visit::visit_item_fn(self, function);
    }

    fn visit_trait_item_fn(&mut self, function: &'ast TraitItemFn) {
        self.note(BareOutcomes::returning(&function.sig), BareOutcomes::RETURNED);
        visit::visit_trait_item_fn(self, function);
    }

    fn visit_item_impl(&mut self, block: &'ast ItemImpl) {
        let own = block.items.iter().filter(|_| block.trait_.is_none()).filter_map(|item| match item {
            ImplItem::Fn(function) => BareOutcomes::returning(&function.sig),
            _ => None,
        });
        self.note(own, BareOutcomes::RETURNED);
        visit::visit_item_impl(self, block);
    }

    fn visit_type_path(&mut self, path: &'ast TypePath) {
        let option = path.path.segments.last().filter(|last| last.ident == "Option");
        let held = option.and_then(|last| Typed::arguments(last).next());
        self.note(held.filter(|ty| matches!(ty, Type::Tuple(unit) if unit.elems.is_empty())), BareOutcomes::WITNESS);
        visit::visit_type_path(self, path);
    }

    fn visit_expr_call(&mut self, call: &'ast ExprCall) {
        let made = |name| matches!(&*call.func, Expr::Path(path) if path.path.is_ident(name));
        let forged =
            call.args.first().filter(|_| made("Ok") && self.file.place() == Place::Tests).and_then(BareOutcomes::code);
        self.note(BareOutcomes::unit(&call.args).filter(|_| made("Some")), BareOutcomes::WITNESS);
        self.note(forged, BareOutcomes::FORGED);
        visit::visit_expr_call(self, call);
    }

    fn visit_expr_method_call(&mut self, call: &'ast ExprMethodCall) {
        let made = call.method == "then_some";
        self.note(BareOutcomes::unit(&call.args).filter(|_| made), BareOutcomes::WITNESS);
        visit::visit_expr_method_call(self, call);
    }

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        Braces::walk(invocation, self);
    }
}
