use std::collections::{BTreeMap, BTreeSet};
use std::iter;

use pipeline::{Gathered, Measure};

use crate::finding::Found;
use crate::hooks::{Descent, Expanded, reads};
use crate::lint::style;
use crate::model::{
    Assign, Binary, Block, Constant, Constness, Ending, Expr, ExprKind, Function, If, Local, Loop, Looping, Macro,
    Mutability, Name, PatternKind,
};

#[derive(Debug, Default)]
pub(crate) struct ExpressionFlow {
    found: Gathered<Found>,
    scopes: Vec<Locals>,
}

#[derive(Debug, Default)]
struct Locals {
    declared: BTreeMap<String, usize>,
    touched: BTreeSet<String>,
}

impl ExpressionFlow {
    const WRITING_MACROS: [&'static str; 2] = ["write", "writeln"];
    const LOOP_FIX: &'static str = "drive an iterator with combinators, const fns excepted";
    const FOR_FIX: &'static str = "drive the iterator with combinators, const fns excepted";
    const ASSIGN_FIX: &'static str = "build the value in one expression or give its type an updater method";

    fn touched(&mut self, name: Option<String>) {
        let scope = self.scopes.last_mut();
        scope.zip(name).map_or_default(|(locals, ident)| {
            locals.touched.joining(BTreeSet::from([ident]));
        });
    }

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

    fn written_to(invocation: Macro<'_>) -> Option<String> {
        let writing = ExpressionFlow::WRITING_MACROS
            .iter()
            .find(|name| invocation.path().single().is_some_and(|single| single == *name));
        writing.and_then(|_| {
            invocation.arguments(|arguments| {
                arguments.first().copied().and_then(ExpressionFlow::assigned_local).map(Name::text)
            })
        })
    }
}

reads! {
    impl Hooks for ExpressionFlow {
        fn constant(&mut self, _: Constant<'_>) -> Descent {
            Descent::Over
        }

        fn function(&mut self, function: Function<'_>) -> Descent {
            let runtime = Some(function.signature().constness()).filter(|constness| *constness == Constness::Runtime);
            let scanned = function.body().and(runtime);
            self.scopes.joining(Vec::from_iter(scanned.map(|_| Locals::default())));
            Descent::from(scanned)
        }

        fn left_function(&mut self, _: Function<'_>) {
            let closed = self.scopes.pop().unwrap_or_default();
            let reassigned = closed.declared.into_iter().filter(|(name, _)| !closed.touched.contains(name));
            let found = reassigned.map(|(_, line)| {
                Found::at(
                    line,
                    "mutable local that is only reassigned",
                    "a mutable binding is borrowed as &mut or has methods called on it",
                )
            });
            self.found.gathering(found.collect());
        }

        fn macro_called(&mut self, invocation: Macro<'_>) -> Expanded {
            self.touched(ExpressionFlow::written_to(invocation));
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
            let (problem, fix) = match looped.looping() {
                Looping::Loop => ("loop", ExpressionFlow::LOOP_FIX),
                Looping::For => ("for loop", ExpressionFlow::FOR_FIX),
                Looping::While => ("while loop", ExpressionFlow::LOOP_FIX),
            };
            self.found.gathering(vec![Found::at(looped.line(), problem, fix)]);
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

        fn local(&mut self, local: Local<'_>) -> Descent {
            let declared = match local.pattern().kind() {
                PatternKind::Binding(binding) => {
                    (binding.mutability() == Mutability::Mutable).then_some(binding.name())
                }
                PatternKind::Path(_) | PatternKind::Or(_) | PatternKind::Other => None,
            };
            let line = local.line();
            let open = self.scopes.pop();
            let grown = open.map(|locals| match declared {
                Some(name) => {
                    let named = locals.declared.into_iter().chain([(name.text(), line)]).collect();
                    Locals { declared: named, ..locals }
                }
                None => locals,
            });
            self.scopes.joining(Vec::from_iter(grown));
            Descent::Into
        }

        fn expr(&mut self, expr: Expr<'_>) -> Descent {
            let touched = match expr.kind() {
                ExprKind::MethodCall(call) => ExpressionFlow::assigned_local(call.receiver()),
                ExprKind::Call(call) => ExpressionFlow::assigned_local(call.func()),
                ExprKind::Reference(reference) => Some(reference)
                    .filter(|borrowed| borrowed.mutability() == Mutability::Mutable)
                    .and_then(|borrowed| ExpressionFlow::assigned_local(borrowed.expr())),
                _ => None,
            };
            self.touched(touched.map(Name::text));
            Descent::Into
        }
    }
}

style!(ExpressionFlow, "control flow is an expression; every branch yields the value the function returns");
