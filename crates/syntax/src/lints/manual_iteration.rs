use std::iter;

use crate::finding::Found;
use crate::gate::Gate;
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::style;
use crate::model::{
    Block, Expr, ExprKind, Function, Held, Identity, Impl, Local, Loop, Looping, Macro, MethodCall, Mutability,
    PatternKind, Statement, Trait,
};

#[derive(Debug, Default)]
pub(crate) struct ManualIteration {
    found: Vec<Found>,
    counting: Vec<Counting>,
}

#[derive(Debug)]
struct Counting {
    local: Identity,
    init: Identity,
    at: usize,
    calls: usize,
    reading: Reading,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reading {
    Waiting,
    Inside,
    Read,
}

impl ManualIteration {
    const ITERATOR_CONSTRUCTORS: [&'static str; 16] = [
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
    const ACCUMULATORS: [&'static str; 4] = ["push", "extend", "insert", "push_str"];

    fn only(body: Block<'_>) -> Option<Statement<'_>> {
        Some(body.statements()).filter(|statements| statements.len() == 1).and_then(|mut statements| statements.next())
    }

    fn accumulator(block: Block<'_>) -> Option<MethodCall<'_>> {
        let guarded =
            iter::successors(ManualIteration::only(block), |statement| match statement.expr().map(Expr::kind) {
                Some(ExprKind::If(branch)) if branch.otherwise().is_none() => {
                    ManualIteration::only(branch.then_block())
                }
                _ => None,
            });
        match guarded.last()?.expr()?.kind() {
            ExprKind::MethodCall(call) => Some(call)
                .filter(|candidate| matches!(candidate.receiver().kind(), ExprKind::Path(_) | ExprKind::Field(_)))
                .filter(|on_place| ManualIteration::ACCUMULATORS.iter().any(|name| on_place.method() == name)),
            _ => None,
        }
    }

    fn read(&mut self, expr: Expr<'_>, reading: Reading) {
        let current = self.counting.last_mut().filter(|counting| counting.init == expr.id());
        current.map_or_default(|counting| counting.reached(reading));
    }

    fn mutable_init(local: Local<'_>) -> Option<Expr<'_>> {
        let mutable = match local.pattern().kind() {
            PatternKind::Binding(binding) => (binding.mutability() == Mutability::Mutable).then_some(local),
            PatternKind::Path(_) | PatternKind::Or(_) | PatternKind::Other => None,
        };
        mutable.and_then(Local::init)
    }
}

#[derive::hooked]
impl Hooks for ManualIteration {
    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        Descent::from(item.attributes().gate().only(Gate::Entered))
    }

    fn item_trait(&mut self, item: Trait<'_>) -> Descent {
        Descent::from(item.attributes().gate().only(Gate::Entered))
    }

    fn function(&mut self, function: Function<'_>) -> Descent {
        let gate = function.attributes().gate();
        Descent::from((function.held() == Held::Declared || gate == Gate::Entered).then_some(gate))
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Statements
    }

    fn looped(&mut self, looped: Loop<'_>) -> Descent {
        let accumulating = Some(looped).filter(|candidate| candidate.looping() == Looping::For);
        self.found.extend(accumulating.and_then(|for_loop| ManualIteration::accumulator(for_loop.body())).map(|_| {
            Found::at(looped.line(), "loop that only accumulates", "extend or collect from an iterator instead")
        }));
        Descent::Into
    }

    fn local(&mut self, local: Local<'_>) -> Descent {
        let at = self.found.len();
        let counting = ManualIteration::mutable_init(local).map(|init| Counting {
            local: local.id(),
            init: init.id(),
            at,
            calls: 0,
            reading: Reading::Waiting,
        });
        self.counting.extend(counting);
        Descent::Into
    }

    fn left_local(&mut self, local: Local<'_>) {
        let counted = self.counting.pop_if(|counting| counting.local == local.id()).filter(|ended| ended.calls > 0);
        counted.map_or_default(|ended| {
            let found = Found::at(
                local.line(),
                "mutable iterator local",
                "drive it with combinators such as format, collect, or fold",
            );
            self.found.insert(ended.at, found);
        });
    }

    fn expr(&mut self, expr: Expr<'_>) -> Descent {
        self.read(expr, Reading::Inside);
        Descent::Into
    }

    fn left_expr(&mut self, expr: Expr<'_>) {
        self.read(expr, Reading::Read);
    }

    fn method_call(&mut self, call: MethodCall<'_>) -> Descent {
        let constructs = ManualIteration::ITERATOR_CONSTRUCTORS.iter().any(|name| call.method() == name);
        self.counting.iter_mut().for_each(|counting| counting.counted(constructs));
        Descent::Into
    }
}

impl Counting {
    fn reached(&mut self, reading: Reading) {
        self.reading = reading;
    }

    fn counted(&mut self, constructs: bool) {
        self.calls += usize::from(constructs && self.reading == Reading::Inside);
    }
}

style!(ManualIteration, Shipped, "iterators are driven by combinators, not by hand");
