use std::iter;

use crate::finding::{Findings, Found};
use crate::hooks::{Descent, Hooks};
use crate::lint::{Lint, Reads};
use crate::model::{Expr, ExprKind, Impl, MethodCall, Name, Path};
use crate::source::Source;

#[derive(Debug)]
pub(crate) struct HiddenLoops {
    found: Vec<Found>,
    host: Host,
    walking: Vec<Walking>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Host {
    Pipeline,
    Elsewhere,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Walking {
    Walk,
    Other,
}

impl HiddenLoops {
    const HOST: &'static str = "pipeline";
    const WALK: &'static str = "Walk";
    const GENERATORS: [&'static str; 2] = ["repeat_with", "from_fn"];
    const SOURCES: [&'static str; 3] = ["repeat", "repeat_with", "from_fn"];
    const DRIVERS: [&'static str; 4] = ["try_fold", "fold", "try_for_each", "for_each"];
    const COUNTED: &'static str = "take";
    const FIX: &'static str = "a loop is a pipeline::Frontier stepped by Walk::walked, or a finite iterator, or \
                               iter::successors over owned levels";

    fn flagged(&mut self, line: usize, problem: &str) {
        let refused = match (self.host, self.walking.last()) {
            (Host::Pipeline, Some(Walking::Walk)) => None,
            (Host::Pipeline | Host::Elsewhere, _) => Some(Found::at(line, problem, HiddenLoops::FIX)),
        };
        self.found.extend(refused);
    }

    fn named(expr: Expr<'_>) -> Option<Name<'_>> {
        match expr.kind() {
            ExprKind::Call(call) => match call.func().kind() {
                ExprKind::Path(path) => path.names().next_back(),
                _ => None,
            },
            _ => None,
        }
    }

    fn sourced(receiver: Expr<'_>) -> Option<String> {
        let chain: Vec<Expr<'_>> = iter::successors(Some(receiver), |link| match link.kind() {
            ExprKind::MethodCall(call) => Some(call.receiver()),
            ExprKind::Paren(inner) => Some(inner),
            _ => None,
        })
        .collect();
        let counted = chain
            .iter()
            .any(|link| matches!(link.kind(), ExprKind::MethodCall(call) if call.method() == HiddenLoops::COUNTED));
        let names = chain.into_iter().filter_map(HiddenLoops::named).map(Name::text);
        names.into_iter().find(|name| HiddenLoops::SOURCES.contains(&name.as_str())).filter(|_endless| !counted)
    }
}

#[derive::hooked]
impl Hooks for HiddenLoops {
    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        let walk = match item.ty().bare().path().and_then(Path::single) {
            Some(name) if name == HiddenLoops::WALK => Walking::Walk,
            _ => Walking::Other,
        };
        self.walking.push(walk);
        Descent::Into
    }

    fn left_implementation(&mut self, _: Impl<'_>) {
        self.walking.pop();
    }

    fn expr(&mut self, expr: Expr<'_>) -> Descent {
        let generator =
            HiddenLoops::named(expr).filter(|name| HiddenLoops::GENERATORS.iter().any(|known| name == known));
        generator.map_or_default(|name| {
            self.flagged(name.line(), &format!("{} generator carrying its state between calls", name.text()));
        });
        Descent::Into
    }

    fn method_call(&mut self, call: MethodCall<'_>) -> Descent {
        let method = call.method();
        let driven = HiddenLoops::DRIVERS.iter().any(|driver| method == driver);
        let source = driven.then(|| HiddenLoops::sourced(call.receiver())).flatten();
        source.map_or_default(|name| {
            self.flagged(method.line(), &format!("{} driven over an endless {name}", method.text()));
        });
        Descent::Into
    }
}

impl<'file> Lint<'file> for HiddenLoops {
    const HEADLINE: &'static str = "no hidden loops: an endless source driven by a fold, or a stateful generator, \
                                    is a while loop the loop lints cannot see";
    const READS: Reads = Reads::All;

    type Fact = Findings;

    fn new(source: &'file Source) -> HiddenLoops {
        let host = match source.own_crate() {
            Some(name) if name == HiddenLoops::HOST => Host::Pipeline,
            Some(_) | None => Host::Elsewhere,
        };
        HiddenLoops { found: Vec::new(), host, walking: Vec::new() }
    }

    fn fact(self, source: &'file Source) -> Findings {
        Findings::found(HiddenLoops::HEADLINE, source.shown(), self.found)
    }
}
