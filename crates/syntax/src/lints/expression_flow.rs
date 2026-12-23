use std::iter;

use pipeline::Gathered;

use crate::finding::Found;
use crate::hooks::{Descent, Expanded, Hooks};
use crate::known::Known;
use crate::lint::style;
use crate::model::{Assign, Binary, Block, Ending, Expr, ExprKind, If, Loop, Looping, Macro, Name};

#[derive(Debug, Default)]
pub(crate) struct ExpressionFlow {
    found: Gathered<Found>,
}

#[derive(strum::Display, strum::EnumMessage, Clone, Copy, Debug)]
enum Stated {
    #[strum(
        to_string = "if or match whose value is dropped",
        message = "let it produce the value the function returns"
    )]
    Dropped,
    #[strum(
        to_string = "if without else yields nothing",
        message = "use then_some, filter, or an else branch that produces the value"
    )]
    Unanswered,
    #[strum(to_string = "{0}", message = "drive an iterator with combinators")]
    Looped(Looping),
    #[strum(
        to_string = "assignment to a local",
        message = "build the value in one expression or give its type an updater method"
    )]
    Assigned,
    #[strum(
        to_string = "compound assignment to a local",
        message = "build the value in one expression or give its type an updater method"
    )]
    Compounded,
}

impl ExpressionFlow {
    fn assigned_local(place: Expr<'_>) -> Option<Name<'_>> {
        let peeled = iter::successors(Some(place), |layer| match layer.kind() {
            ExprKind::Field(inner) | ExprKind::Index(inner) | ExprKind::Paren(inner) => Some(inner),
            _ => None,
        });
        match peeled.last()?.kind() {
            ExprKind::Path(path) => path.single().filter(|ident| ident.known() != Some(Known::Own)),
            _ => None,
        }
    }
}

impl Hooks for ExpressionFlow {
    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Statements
    }

    fn block(&mut self, block: Block<'_>) -> Descent {
        let last = block.statements().len().checked_sub(1);
        let branching = block.statements().enumerate().filter(|(_, statement)| {
            statement.expr().is_some_and(|expr| matches!(expr.kind(), ExprKind::If | ExprKind::Match(_)))
        });
        let dropped = branching.filter(|(at, statement)| statement.ending() == Ending::Closed || Some(*at) != last);
        self.found.gathering(dropped.map(|(_, statement)| statement.line().found(&Stated::Dropped)).collect());
        Descent::Into
    }

    fn branch(&mut self, expr: If<'_>) -> Descent {
        let found = expr.otherwise().is_none().then(|| expr.line().found(&Stated::Unanswered));
        self.found.gathering(Vec::from_iter(found));
        Descent::Into
    }

    fn looped(&mut self, looped: Loop<'_>) -> Descent {
        self.found.gathering(vec![looped.line().found(&Stated::Looped(looped.looping()))]);
        Descent::Into
    }

    fn assign(&mut self, expr: Assign<'_>) -> Descent {
        let local = ExpressionFlow::assigned_local(expr.target());
        self.found.gathering(Vec::from_iter(local.map(|_| expr.line().found(&Stated::Assigned))));
        Descent::Into
    }

    fn binary(&mut self, expr: Binary<'_>) -> Descent {
        let local = ExpressionFlow::assigned_local(expr.target()).and(expr.compound());
        self.found.gathering(Vec::from_iter(local.map(|line| line.found(&Stated::Compounded))));
        Descent::Into
    }
}

style!(ExpressionFlow);
