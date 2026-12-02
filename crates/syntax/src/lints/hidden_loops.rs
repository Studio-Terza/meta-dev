use std::iter;

use proc_macro2::{Ident, Span};
use syn::{Expr, ExprMethodCall, ItemImpl};

use crate::finding::{Findings, Found};
use crate::hooks::{Descent, Hooks};
use crate::lint::{Lint, Reads};
use crate::source::Source;
use crate::tokens::Tokens;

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

    fn flagged(&mut self, span: Span, problem: &str) {
        let refused = match (self.host, self.walking.last()) {
            (Host::Pipeline, Some(Walking::Walk)) => None,
            (Host::Pipeline | Host::Elsewhere, _) => Some(Found::spanned(span, problem, HiddenLoops::FIX)),
        };
        self.found.extend(refused);
    }

    fn named(expr: &Expr) -> Option<&Ident> {
        match expr {
            Expr::Call(call) => match &*call.func {
                Expr::Path(path) => path.path.segments.last().map(|segment| &segment.ident),
                _ => None,
            },
            _ => None,
        }
    }

    fn sourced(receiver: &Expr) -> Option<String> {
        let chain: Vec<&Expr> = iter::successors(Some(receiver), |link| match link {
            Expr::MethodCall(call) => Some(&*call.receiver),
            Expr::Paren(paren) => Some(&*paren.expr),
            _ => None,
        })
        .collect();
        let counted =
            chain.iter().any(|link| matches!(link, Expr::MethodCall(call) if call.method == HiddenLoops::COUNTED));
        let names = chain.into_iter().filter_map(HiddenLoops::named).map(ToString::to_string);
        names.into_iter().find(|name| HiddenLoops::SOURCES.contains(&name.as_str())).filter(|_endless| !counted)
    }
}

#[derive::hooked]
impl Hooks for HiddenLoops {
    fn item_impl(&mut self, item: &ItemImpl) -> Descent {
        let walk = match Tokens::bare(&item.self_ty) {
            syn::Type::Path(path) if path.path.is_ident(HiddenLoops::WALK) => Walking::Walk,
            _ => Walking::Other,
        };
        self.walking.push(walk);
        Descent::Into
    }

    fn left_item_impl(&mut self, _: &ItemImpl) {
        self.walking.pop();
    }

    fn expr(&mut self, expr: &Expr) -> Descent {
        let generator =
            HiddenLoops::named(expr).filter(|name| HiddenLoops::GENERATORS.iter().any(|known| *name == known));
        generator.map_or_default(|name| {
            self.flagged(name.span(), &format!("{name} generator carrying its state between calls"));
        });
        Descent::Into
    }

    fn expr_method_call(&mut self, call: &ExprMethodCall) -> Descent {
        let driven = HiddenLoops::DRIVERS.iter().any(|driver| call.method == driver);
        let source = driven.then(|| HiddenLoops::sourced(&call.receiver)).flatten();
        source.map_or_default(|name| {
            self.flagged(call.method.span(), &format!("{} driven over an endless {name}", call.method));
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
