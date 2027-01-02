use proc_macro2::{Ident, TokenStream, TokenTree};
use syn::visit::{self, Visit};
use syn::{Local, LocalInit, Macro, Pat, PatTupleStruct};

use crate::file::Place;
use crate::lints::{Lint, Search};
use crate::metadata::Charter;

#[derive(Debug)]
pub(crate) struct CaughtErrors;

impl Lint for CaughtErrors {
    const HEADLINE: &'static str =
        "an error leaves by ? alone: only a port, where another's error becomes our answer, looks inside a Result";
}

impl CaughtErrors {
    const CAUGHT: &'static str = "a pattern of a Result; pass the error on with ?";
    const SIDES: [&'static str; 2] = ["Ok", "Err"];

    fn side(name: &Ident) -> Option<&Ident> {
        CaughtErrors::SIDES.iter().any(|side| name == side).then_some(name)
    }

    fn spelled(tokens: TokenStream) -> Option<Ident> {
        tokens.into_iter().find_map(|tree| match tree {
            TokenTree::Ident(name) => CaughtErrors::side(&name).cloned(),
            TokenTree::Group(group) => CaughtErrors::spelled(group.stream()),
            TokenTree::Punct(_) | TokenTree::Literal(_) => None,
        })
    }
}

impl Search<'_, CaughtErrors> {
    fn caught(&mut self, side: Option<&Ident>) {
        let ported = self.file.charter() == Charter::Port && self.file.place() == Place::Shipped;
        self.note(side.filter(|_side| !ported), CaughtErrors::CAUGHT);
    }
}

impl<'ast> Visit<'ast> for Search<'_, CaughtErrors> {
    fn visit_local(&mut self, local: &'ast Local) {
        match (&local.pat, &local.init) {
            (Pat::TupleStruct(whole), Some(LocalInit { expr, diverge: None, .. })) => {
                let _inner = whole.elems.iter().map(|held| self.visit_pat(held)).count();
                self.visit_expr(expr);
            }
            _ => visit::visit_local(self, local),
        }
    }

    fn visit_pat_tuple_struct(&mut self, pattern: &'ast PatTupleStruct) {
        self.caught(pattern.path.segments.last().and_then(|segment| CaughtErrors::side(&segment.ident)));
        visit::visit_pat_tuple_struct(self, pattern);
    }

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        let matching = invocation.path.is_ident("matches").then(|| invocation.tokens.clone());
        self.caught(matching.and_then(CaughtErrors::spelled).as_ref());
    }
}
