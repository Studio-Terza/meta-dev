use file_ports::{Location, Part};
use syn::visit::{self, Visit};
use syn::{Expr, ExprCall, ExprLit, ExprMethodCall, ImplItemConst, ItemConst, Lit, Macro};

use crate::braces::Braces;
use crate::file::Place;
use crate::lints::{Lint, Search};

#[derive(Debug)]
pub(crate) struct TestPaths;

impl Lint for TestPaths {
    const HEADLINE: &'static str = "no test reads the workspace: a test path never climbs out of its crate; move a check of the repository to the CI job that owns it";
}

impl TestPaths {
    fn climbing(written: &str) -> Option<Location> {
        let path = Location::from(written);
        let depths = path.components().scan(Some(0_usize), |depth, step| {
            *depth = depth.and_then(|at| match step {
                Part::Up => at.checked_sub(1),
                Part::Named(_) => at.checked_add(1),
                Part::Current | Part::Root => Some(at),
            });
            Some(*depth)
        });
        depths.last().is_some_and(|depth| depth.is_none()).then_some(path)
    }
}

impl Search<'_, TestPaths> {
    fn given<'ast>(&mut self, values: impl IntoIterator<Item = &'ast Expr>) {
        let tests = self.file.place() == Place::Tests;
        let climbing = values.into_iter().filter(|value| match value {
            Expr::Lit(ExprLit { lit: Lit::Str(text), .. }) => TestPaths::climbing(&text.value()).is_some(),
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

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        Braces::walk(invocation, self);
    }
}
