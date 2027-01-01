use file_ports::Location;
use syn::visit::{self, Visit};
use syn::{Expr, ExprCall, ExprLit, ExprMethodCall, ImplItemConst, ItemConst, Lit};

use crate::file::Place;
use crate::lints::{Lint, Search};

#[derive(Debug)]
pub(crate) struct TestPaths;

impl Lint for TestPaths {
    const HEADLINE: &'static str = "no test reads the workspace: a test path never climbs out of its crate; move a check of the repository to the CI job that owns it";
}

impl Search<'_, TestPaths> {
    fn given<'ast>(&mut self, values: impl IntoIterator<Item = &'ast Expr>) {
        let tests = self.file.place() == Place::Tests;
        let above = Some(Location::from(".."));
        let climbing = values.into_iter().filter(|value| match value {
            Expr::Lit(ExprLit { lit: Lit::Str(text), .. }) => Location::from(text.value()).normalized().top() == above,
            _ => false,
        });
        self.note(climbing.filter(|_| tests), "a test path that leaves its crate");
    }
}

impl<'ast> Visit<'ast> for Search<'_, TestPaths> {
    fn visit_expr_call(&mut self, call: &'ast ExprCall) {
        self.given(&call.args);
        visit::visit_expr_call(self, call);
    }

    fn visit_expr_method_call(&mut self, call: &'ast ExprMethodCall) {
        self.given(&call.args);
        visit::visit_expr_method_call(self, call);
    }

    fn visit_item_const(&mut self, item: &'ast ItemConst) {
        self.given([&*item.expr]);
        visit::visit_item_const(self, item);
    }

    fn visit_impl_item_const(&mut self, item: &'ast ImplItemConst) {
        self.given([&item.expr]);
        visit::visit_impl_item_const(self, item);
    }
}
