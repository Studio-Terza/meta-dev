use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use file_ports::Location;

use pipeline::{Edges, Measure};

use crate::finding::{Finding, Found};
use crate::hooks::{Descent, Hooks};
use crate::lint::{Fact, Lint, Reads};
use crate::model::{Expr, ExprKind, Function, Held, Impl, MethodCall, Name};
use crate::source::Source;
use crate::workspace::Package;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Callable {
    root: Arc<Location>,
    owner: Option<String>,
    name: String,
    via: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Named<'callable> {
    root: &'callable Arc<Location>,
    owner: Option<&'callable String>,
    name: &'callable String,
}

#[derive(Clone, Debug)]
pub(crate) struct Spot {
    path: Arc<Location>,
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
    traits: Vec<Option<String>>,
    open: Vec<Callable>,
    facts: Vec<CallFact>,
}

impl CallCycles<'_> {
    const SELF_VALUE: &'static str = "self";
    const SELF_TYPE: &'static str = "Self";
    const FIX: &'static str = "a loop over steps is a request machine whose only way back is the driver's turn \
                               through State::next; a walk over a structure is a derived traversal (syn's Visit, an \
                               iterator, a derive), not hand recursion";

    fn callable(&self, owner: Option<String>, name: String, via: Option<String>) -> Callable {
        Callable { root: Arc::clone(self.source.module().crate_root()), owner, name, via }
    }

    fn defined(&mut self, name: String, line: usize) -> Descent {
        let owner = self.owners.last().cloned().flatten();
        let via = self.traits.last().cloned().flatten();
        let caller = self.callable(owner, name, via);
        self.facts.push(CallFact { caller: caller.clone(), called: None, spot: self.spot(line) });
        self.open.push(caller);
        Descent::Into
    }

    fn spot(&self, line: usize) -> Spot {
        Spot { path: Arc::clone(self.source.shown()), line }
    }

    fn call(&self, owner: Option<String>, name: String, line: usize, via: Option<String>) -> Option<CallFact> {
        let called = self.callable(owner, name, via);
        self.open.last().map(|caller| CallFact { caller: caller.clone(), called: Some(called), spot: self.spot(line) })
    }
}

#[derive::hooked]
impl Hooks for CallCycles<'_> {
    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        self.owners.push(item.ty().bare().last().map(|segment| segment.name().text()));
        self.traits.push(item.implemented().map(crate::model::Path::written));
        Descent::Into
    }

    fn left_implementation(&mut self, _: Impl<'_>) {
        self.owners.pop();
        self.traits.pop();
    }

    fn function(&mut self, function: Function<'_>) -> Descent {
        let name = function.signature().name();
        match function.held() {
            Held::Free => {
                self.owners.push(None);
                self.traits.push(None);
                self.defined(name.text(), name.line())
            }
            Held::Member => self.defined(name.text(), name.line()),
            Held::Declared => Descent::Into,
        }
    }

    fn left_function(&mut self, function: Function<'_>) {
        match function.held() {
            Held::Free => {
                self.open.pop();
                self.owners.pop();
                self.traits.pop();
            }
            Held::Member => {
                self.open.pop();
            }
            Held::Declared => {}
        }
    }

    fn method_call(&mut self, call: MethodCall<'_>) -> Descent {
        let on_self = matches!(call.receiver().kind(), ExprKind::Path(path) if path.single().is_some_and(|name| name == CallCycles::SELF_VALUE));
        let owner = self.owners.last().cloned().flatten();
        let via = self.traits.last().cloned().flatten();
        let method = call.method();
        let fact = on_self.then(|| self.call(owner, method.text(), method.line(), via)).flatten();
        self.facts.extend(fact);
        Descent::Into
    }

    fn expr(&mut self, expr: Expr<'_>) -> Descent {
        let function = match expr.kind() {
            ExprKind::Call(call) => match call.func().kind() {
                ExprKind::Path(function) => Some(function),
                _ => None,
            },
            _ => None,
        };
        let segments: Vec<String> = function.map_or_default(crate::model::Path::spelled);
        let line = function.and_then(|path| path.names().next_back()).map_or(0, Name::line);
        let current = self.owners.last().cloned().flatten();
        let via = self.traits.last().cloned().flatten();
        let fact = match segments.as_slice() {
            [name] => self.call(None, name.clone(), line, None),
            [.., written, name] if written == CallCycles::SELF_TYPE => self.call(current, name.clone(), line, via),
            [.., written, name] => self.call(Some(written.clone()), name.clone(), line, None),
            [] => None,
        };
        self.facts.extend(fact);
        Descent::Into
    }
}

impl<'file> Lint<'file> for CallCycles<'file> {
    const HEADLINE: &'static str = "no function reaches itself through hand-written calls; machines loop through \
                                    State::next and structures are walked by derived traversals";
    const READS: Reads = Reads::All;

    type Fact = CallFacts;

    fn new(source: &'file Source) -> CallCycles<'file> {
        CallCycles { source, owners: Vec::new(), traits: Vec::new(), open: Vec::new(), facts: Vec::new() }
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
        let inherent: BTreeMap<Named<'_>, &Callable> = defined
            .keys()
            .filter(|callable| callable.via.is_none())
            .map(|callable| (callable.named(), callable))
            .collect();
        let calls = Edges::total(self.0.iter().filter_map(|fact| {
            let named = fact.called.as_ref()?;
            let same_impl = defined.get_key_value(named).map(|(callable, _spot)| callable);
            let called = same_impl.or_else(|| inherent.get(&named.named()).copied())?;
            Some(Edges::edge(fact.caller.clone(), called.clone()))
        }));
        let reaches: BTreeMap<&Callable, BTreeSet<&Callable>> =
            calls.nodes().map(|node| (node, calls.reachable(calls.targets(node).into_iter().flatten()))).collect();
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

impl Callable {
    fn named(&self) -> Named<'_> {
        Named { root: &self.root, owner: self.owner.as_ref(), name: &self.name }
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
