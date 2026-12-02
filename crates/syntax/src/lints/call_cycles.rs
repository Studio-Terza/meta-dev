use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::iter;
use std::path::Path;
use std::sync::Arc;

use pipeline::{Edges, Measure};
use syn::{Expr, ExprMethodCall, ImplItemFn, ItemFn, ItemImpl, ItemTrait, Type};

use crate::finding::{Finding, Found};
use crate::hooks::{Descent, Hooks};
use crate::lint::{Fact, Lint, Reads};
use crate::source::Source;
use crate::workspace::Package;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Callable {
    root: Arc<Path>,
    owner: Option<String>,
    name: String,
}

#[derive(Clone, Debug)]
pub(crate) struct Spot {
    path: Arc<Path>,
    line: usize,
}

#[derive(Debug)]
pub(crate) struct CallFact {
    caller: Callable,
    called: Option<Callable>,
    spot: Spot,
}

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct CallFacts(Vec<CallFact>);
}

#[derive(Debug)]
pub(crate) struct CallCycles<'file> {
    source: &'file Source,
    owners: Vec<Option<String>>,
    open: Vec<Callable>,
    facts: Vec<CallFact>,
}

impl CallCycles<'_> {
    const SELF_VALUE: &'static str = "self";
    const SELF_TYPE: &'static str = "Self";
    const FIX: &'static str = "recursion stays inside one type's methods, over that type's own structure; a loop over \
                               steps is a request machine whose only way back is the driver's turn through State::next";

    fn owner(written: &Type) -> Option<String> {
        match written {
            Type::Path(path) => path.path.segments.last().map(|segment| segment.ident.to_string()),
            Type::Reference(reference) => CallCycles::owner(&reference.elem),
            _ => None,
        }
    }

    fn callable(&self, owner: Option<String>, name: String) -> Callable {
        Callable { root: Arc::clone(self.source.module().crate_root()), owner, name }
    }

    fn defined(&mut self, name: String, line: usize) -> Descent {
        let owner = self.owners.last().cloned().flatten();
        let caller = self.callable(owner, name);
        self.facts.push(CallFact { caller: caller.clone(), called: None, spot: self.spot(line) });
        self.open.push(caller);
        Descent::Into
    }

    fn spot(&self, line: usize) -> Spot {
        Spot { path: Arc::clone(self.source.shown()), line }
    }

    fn call(&self, owner: Option<String>, name: String, line: usize) -> Option<CallFact> {
        let called = self.callable(owner, name);
        self.open.last().map(|caller| CallFact { caller: caller.clone(), called: Some(called), spot: self.spot(line) })
    }
}

impl Hooks for CallCycles<'_> {
    fn item_impl(&mut self, item: &ItemImpl) -> Descent {
        self.owners.push(CallCycles::owner(&item.self_ty));
        Descent::Into
    }

    fn left_item_impl(&mut self, _: &ItemImpl) {
        self.owners.pop();
    }

    fn item_trait(&mut self, item: &ItemTrait) -> Descent {
        self.owners.push(Some(item.ident.to_string()));
        Descent::Into
    }

    fn left_item_trait(&mut self, _: &ItemTrait) {
        self.owners.pop();
    }

    fn impl_item_fn(&mut self, function: &ImplItemFn) -> Descent {
        self.defined(function.sig.ident.to_string(), function.sig.ident.span().start().line)
    }

    fn left_impl_item_fn(&mut self, _: &ImplItemFn) {
        self.open.pop();
    }

    fn item_fn(&mut self, function: &ItemFn) -> Descent {
        self.owners.push(None);
        self.defined(function.sig.ident.to_string(), function.sig.ident.span().start().line)
    }

    fn left_item_fn(&mut self, _: &ItemFn) {
        self.open.pop();
        self.owners.pop();
    }

    fn expr_method_call(&mut self, call: &ExprMethodCall) -> Descent {
        let on_self = matches!(&*call.receiver, Expr::Path(path) if path.path.is_ident(CallCycles::SELF_VALUE));
        let owner = self.owners.last().cloned().flatten();
        let line = call.method.span().start().line;
        let fact = on_self.then(|| self.call(owner, call.method.to_string(), line)).flatten();
        self.facts.extend(fact);
        Descent::Into
    }

    fn expr(&mut self, expr: &Expr) -> Descent {
        let function = match expr {
            Expr::Call(call) => match &*call.func {
                Expr::Path(function) => Some(&function.path),
                _ => None,
            },
            _ => None,
        };
        let segments: Vec<String> =
            function.map_or_default(|path| path.segments.iter().map(|segment| segment.ident.to_string()).collect());
        let line =
            function.and_then(|path| path.segments.last()).map_or(0, |segment| segment.ident.span().start().line);
        let current = self.owners.last().cloned().flatten();
        let target = match segments.as_slice() {
            [name] => Some((None, name.clone())),
            [.., written, name] if written == CallCycles::SELF_TYPE => Some((current, name.clone())),
            [.., written, name] => Some((Some(written.clone()), name.clone())),
            [] => None,
        };
        let fact = target.and_then(|(owner, name)| self.call(owner, name, line));
        self.facts.extend(fact);
        Descent::Into
    }
}

impl<'file> Lint<'file> for CallCycles<'file> {
    const HEADLINE: &'static str = "functions of different types never call each other in a cycle; outside one type's \
                                    algebra, a loop is a machine's turn through State::next";
    const READS: Reads = Reads::All;

    type Fact = CallFacts;

    fn new(source: &'file Source) -> CallCycles<'file> {
        CallCycles { source, owners: Vec::new(), open: Vec::new(), facts: Vec::new() }
    }

    fn fact(self, _: &'file Source) -> CallFacts {
        CallFacts(self.facts)
    }
}

impl Fact for CallFacts {
    fn findings(self, _: &[Arc<Package>]) -> Vec<Finding> {
        let defined: BTreeMap<Callable, Spot> = self
            .0
            .iter()
            .filter(|fact| fact.called.is_none())
            .map(|fact| (fact.caller.clone(), fact.spot.clone()))
            .collect();
        let calls = Edges::total(self.0.into_iter().filter_map(|fact| {
            let called = fact.called.filter(|target| defined.contains_key(target))?;
            Some(Edges::edge(fact.caller, called))
        }));
        let reaches: BTreeMap<&Callable, BTreeSet<&Callable>> =
            calls.nodes().map(|node| (node, CallFacts::reach(&calls, node))).collect();
        let cycles: BTreeSet<BTreeSet<&Callable>> = reaches
            .iter()
            .filter(|(node, reached)| reached.contains(*node))
            .map(|(node, reached)| {
                let back = |other: &&&Callable| reaches.get(**other).is_some_and(|known| known.contains(*node));
                reached.iter().filter(back).copied().collect()
            })
            .collect();
        cycles
            .iter()
            .filter(|cycle| CallFacts::algebra(cycle).is_none())
            .filter_map(|cycle| {
                let first = cycle.first()?;
                let spot = defined.get(*first)?;
                let named: Vec<String> = cycle.iter().map(ToString::to_string).collect();
                let calling = if named.len() == 1 { "calls itself" } else { "call each other" };
                let problem = format_args!("{} {calling}", named.join(", "));
                Some(Found::at(spot.line, problem, CallCycles::FIX).in_file(CallCycles::HEADLINE, &spot.path))
            })
            .collect()
    }
}

impl CallFacts {
    fn algebra<'cycle>(cycle: &BTreeSet<&'cycle Callable>) -> Option<&'cycle String> {
        let owners: BTreeSet<(&Arc<Path>, Option<&String>)> =
            cycle.iter().map(|callable| (&callable.root, callable.owner.as_ref())).collect();
        let only = owners.first().filter(|_single| owners.len() == 1);
        only.and_then(|(_root, owner)| *owner)
    }

    fn reach<'graph>(calls: &'graph Edges<Callable, Callable>, start: &'graph Callable) -> BTreeSet<&'graph Callable> {
        let next = |known: &BTreeSet<&'graph Callable>| -> BTreeSet<&'graph Callable> {
            known.iter().flat_map(|node| calls.targets(node).into_iter().flatten()).collect()
        };
        let first: BTreeSet<&Callable> = calls.targets(start).into_iter().flatten().collect();
        let grown = iter::successors(Some(first), |known| {
            let reached: BTreeSet<&Callable> = next(known).difference(known).copied().collect();
            reached.first().map(|_| known.union(&reached).copied().collect())
        });
        grown.last().unwrap_or_default()
    }
}

impl fmt::Display for Callable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.owner {
            Some(owner) => write!(formatter, "{owner}::{}", self.name),
            None => formatter.write_str(&self.name),
        }
    }
}
