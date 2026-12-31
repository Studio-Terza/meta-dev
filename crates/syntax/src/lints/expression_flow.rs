use std::iter;

use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{BinOp, Block, Expr, ExprAssign, ExprBinary, ExprForLoop, ExprIf, ExprLoop, ExprWhile, Ident, Macro, Stmt};

use crate::braces::Braces;
use crate::lints::{Lint, Search};

#[derive(Debug)]
pub(crate) struct ExpressionFlow;

impl Lint for ExpressionFlow {
    const HEADLINE: &'static str = "control flow is an expression; every branch yields the value the function returns";
}

impl ExpressionFlow {
    const LOOPED: &'static str = "a loop; drive an iterator with combinators";
}

impl Search<'_, ExpressionFlow> {
    fn assigned(&mut self, place: &Expr, operator: Option<&impl Spanned>) {
        let peeled = iter::successors(Some(place), |layer| match layer {
            Expr::Field(field) => Some(&*field.base),
            Expr::Index(index) => Some(&*index.expr),
            Expr::Paren(paren) => Some(&*paren.expr),
            _ => None,
        });
        let local: Option<&Ident> = match peeled.last() {
            Some(Expr::Path(path)) => path.path.get_ident().filter(|name| *name != "self"),
            _ => None,
        };
        self.note(local.and(operator), "assignment to a local; build the value in one expression");
    }
}

impl<'ast> Visit<'ast> for Search<'_, ExpressionFlow> {
    fn visit_block(&mut self, block: &'ast Block) {
        let last = block.stmts.len().saturating_sub(1);
        let dropped = block.stmts.iter().enumerate().filter(|(at, statement)| match statement {
            Stmt::Expr(Expr::If(_) | Expr::Match(_), ended) => ended.is_some() || *at != last,
            _ => false,
        });
        self.note(dropped.map(|(_, statement)| statement), "an if or match whose value is dropped");
        visit::visit_block(self, block);
    }

    fn visit_expr_if(&mut self, branch: &'ast ExprIf) {
        self.note(branch.else_branch.is_none().then_some(branch), "an if without else yields nothing");
        visit::visit_expr_if(self, branch);
    }

    fn visit_expr_loop(&mut self, looped: &'ast ExprLoop) {
        self.note([looped], ExpressionFlow::LOOPED);
        visit::visit_expr_loop(self, looped);
    }

    fn visit_expr_for_loop(&mut self, looped: &'ast ExprForLoop) {
        self.note([looped], ExpressionFlow::LOOPED);
        visit::visit_expr_for_loop(self, looped);
    }

    fn visit_expr_while(&mut self, looped: &'ast ExprWhile) {
        self.note([looped], ExpressionFlow::LOOPED);
        visit::visit_expr_while(self, looped);
    }

    fn visit_expr_assign(&mut self, assign: &'ast ExprAssign) {
        self.assigned(&assign.left, Some(&assign.eq_token));
        visit::visit_expr_assign(self, assign);
    }

    fn visit_expr_binary(&mut self, binary: &'ast ExprBinary) {
        let assigning = match binary.op {
            BinOp::AddAssign(_)
            | BinOp::SubAssign(_)
            | BinOp::MulAssign(_)
            | BinOp::DivAssign(_)
            | BinOp::RemAssign(_)
            | BinOp::BitXorAssign(_)
            | BinOp::BitAndAssign(_)
            | BinOp::BitOrAssign(_)
            | BinOp::ShlAssign(_)
            | BinOp::ShrAssign(_) => Some(&binary.op),
            _ => None,
        };
        self.assigned(&binary.left, assigning);
        visit::visit_expr_binary(self, binary);
    }

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        Braces::walk(invocation, self);
    }
}
