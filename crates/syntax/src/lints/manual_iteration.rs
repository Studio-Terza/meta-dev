use std::mem;

use pipeline::Measure;

use crate::finding::Found;
use crate::hooks::{Descent, Expanded, reads};
use crate::lint::style;
use crate::model::{Expr, Identity, Local, Macro, MethodCall, Mutability, PatternKind};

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

reads! {
    impl Hooks for ManualIteration {
        fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
            Expanded::Statements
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
            self.counting.joining(Vec::from_iter(counting));
            Descent::Into
        }

        fn left_local(&mut self, local: Local<'_>) {
            let counted = self.counting.pop_if(|counting| counting.local == local.id()).filter(|ended| ended.calls > 0);
            counted.map_or_default(|ended| {
                let found = Found::at(
                    local.line(),
                    "mutable iterator local",
                    "drive it with combinators such as format, collect, or sum",
                );
                let mut earlier = mem::take(&mut self.found);
                let later = earlier.split_off(ended.at);
                self.found = earlier.into_iter().chain([found]).chain(later).collect();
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
            let counting = mem::take(&mut self.counting);
            self.counting = counting.into_iter().map(|each| each.counted(constructs)).collect();
            Descent::Into
        }
    }
}

impl Counting {
    fn reached(&mut self, reading: Reading) {
        self.reading = reading;
    }

    fn counted(self, constructs: bool) -> Counting {
        let counted = usize::from(constructs && self.reading == Reading::Inside);
        Counting { calls: self.calls.saturating_add(counted), ..self }
    }
}

style!(ManualIteration, "iterators are driven by combinators, not by hand");
