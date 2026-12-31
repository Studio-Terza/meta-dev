use std::iter;

use syn::visit::{self, Visit};
use syn::{Expr, ExprMethodCall, Local, Pat};

use crate::lints::{Lint, Search};

#[derive(Debug)]
pub(crate) struct ManualIteration;

impl Lint for ManualIteration {
    const HEADLINE: &'static str = "iterators are driven by combinators such as format, collect or sum, not by hand";
}

impl ManualIteration {
    const ITERATING: [&'static str; 16] = [
        "iter",
        "iter_mut",
        "into_iter",
        "chars",
        "bytes",
        "lines",
        "split",
        "split_whitespace",
        "rev",
        "skip",
        "take",
        "zip",
        "enumerate",
        "map",
        "filter",
        "peekable",
    ];

    fn called(made: &Expr) -> Option<&ExprMethodCall> {
        let Expr::MethodCall(call) = made else { return None };
        Some(call)
    }

    fn iterating(made: &Expr) -> Option<&ExprMethodCall> {
        let mut chain = iter::successors(ManualIteration::called(made), |call| ManualIteration::called(&call.receiver));
        chain.find(|call| ManualIteration::ITERATING.iter().any(|name| call.method == name))
    }
}

impl<'ast> Visit<'ast> for Search<'_, ManualIteration> {
    fn visit_local(&mut self, local: &'ast Local) {
        let changing = matches!(&local.pat, Pat::Ident(name) if name.mutability.is_some());
        let made = local.init.as_ref().filter(|_| changing).and_then(|init| ManualIteration::iterating(&init.expr));
        self.note(made.map(|_| local), "a mutable iterator local");
        visit::visit_local(self, local);
    }
}
