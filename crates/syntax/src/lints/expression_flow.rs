use std::iter;

use pipeline::Gathered;

use crate::finding::Found;
use crate::hooks::{Descent, Expanded, Hooks, Node, Nodes};
use crate::lint::style;
use crate::model::{Assign, Binary, Block, Ending, Expr, ExprKind, If, Loop, Macro, Name};

#[derive(Debug, Default)]
pub(crate) struct ExpressionFlow {
    found: Gathered<Found>,
}

impl ExpressionFlow {
    const LOOP_FIX: &'static str = "drive an iterator with combinators";
    const ASSIGN_FIX: &'static str = "build the value in one expression or give its type an updater method";

    fn assigned_local(place: Expr<'_>) -> Option<Name<'_>> {
        let peeled = iter::successors(Some(place), |layer| match layer.kind() {
            ExprKind::Field(inner) | ExprKind::Index(inner) | ExprKind::Paren(inner) => Some(inner),
            _ => None,
        });
        match peeled.last()?.kind() {
            ExprKind::Path(path) => path.single().filter(|ident| *ident != "self"),
            _ => None,
        }
    }
}

impl Hooks for ExpressionFlow {
    const READS: Nodes = Nodes::of(&[Node::Macro, Node::Block, Node::If, Node::Loop, Node::Assign, Node::Binary]);

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Statements
    }

    fn block(&mut self, block: Block<'_>) -> Descent {
        let last = block.statements().len().checked_sub(1);
        let branching = block.statements().enumerate().filter(|(_, statement)| {
            statement.expr().is_some_and(|expr| matches!(expr.kind(), ExprKind::If | ExprKind::Match(_)))
        });
        let dropped = branching.filter(|(at, statement)| statement.ending() == Ending::Closed || Some(*at) != last);
        let found: Vec<Found> = dropped
            .map(|(_, statement)| {
                Found::at(
                    statement.line(),
                    "if or match whose value is dropped",
                    "let it produce the value the function returns",
                )
            })
            .collect();
        self.found.gathering(found);
        Descent::Into
    }

    fn branch(&mut self, expr: If<'_>) -> Descent {
        let found = expr.otherwise().is_none().then(|| {
            Found::at(
                expr.line(),
                "if without else yields nothing",
                "use then_some, filter, or an else branch that produces the value",
            )
        });
        self.found.gathering(Vec::from_iter(found));
        Descent::Into
    }

    fn looped(&mut self, looped: Loop<'_>) -> Descent {
        self.found.gathering(vec![Found::at(looped.line(), looped.looping(), ExpressionFlow::LOOP_FIX)]);
        Descent::Into
    }

    fn assign(&mut self, expr: Assign<'_>) -> Descent {
        let local = ExpressionFlow::assigned_local(expr.target());
        let found = local.map(|_| Found::at(expr.line(), "assignment to a local", ExpressionFlow::ASSIGN_FIX));
        self.found.gathering(Vec::from_iter(found));
        Descent::Into
    }

    fn binary(&mut self, expr: Binary<'_>) -> Descent {
        let local = ExpressionFlow::assigned_local(expr.target()).and(expr.compound());
        let found = local.map(|line| Found::at(line, "compound assignment to a local", ExpressionFlow::ASSIGN_FIX));
        self.found.gathering(Vec::from_iter(found));
        Descent::Into
    }
}

style!(ExpressionFlow, "control flow is an expression; every branch yields the value the function returns");
