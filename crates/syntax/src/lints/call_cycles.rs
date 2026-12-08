use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use file_ports::Location;

use pipeline::{Edges, Measure};

use newtype::Wrapping;

use crate::claims::{Claim, Claimed, Claims, Grain, Item, Kind, Relation, Step};
use crate::finding::{Finding, Findings, Found};
use crate::hooks::{Descent, Hooks};
use crate::lint::Lint;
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

    type Fact = Findings;

    fn new(source: &'file Source) -> CallCycles<'file> {
        CallCycles { source, owners: Vec::new(), traits: Vec::new(), open: Vec::new(), facts: Vec::new() }
    }

    fn fact(self, _: &'file Source) -> Findings {
        Findings::default()
    }

    fn claimed(&self, source: &'file Source) -> Claims {
        let krate = source.package().crate_name();
        let held = self.facts.iter().map(|fact| {
            let caller = fact.caller.item(&krate);
            match fact.called.as_ref() {
                Some(reached) => Claim::new(caller, Relation::Calls, reached.item(&krate), fact.spot.line),
                None => Claim::new(caller.crated(Grain::Rooted), Relation::Declares, caller, fact.spot.line),
            }
        });
        Claims::of(held)
    }

    fn judged(claimed: &Claimed, _: &[Arc<Package>]) -> Vec<Finding> {
        CallCycles::judging(claimed)
    }
}

impl Callable {
    fn item(&self, krate: &str) -> Item {
        let root = [Step::of(Kind::Module, &self.root.display().to_string())];
        let owner = self.owner.iter().map(|owner| Step::of(Kind::Type, owner));
        let via = self.via.iter().map(|via| Step::of(Kind::Trait, via));
        let named = [Step::of(Kind::Term, &self.name)];
        Item::stepped(krate, root.into_iter().chain(owner).chain(via).chain(named).collect())
    }
}

impl CallCycles<'_> {
    fn inherent(item: &Item) -> Vec<Step> {
        item.steps().iter().filter(|step| step.kinded(Kind::Trait).is_none()).cloned().collect()
    }

    fn judging(claimed: &Claimed) -> Vec<Finding> {
        let defined: BTreeMap<&Item, Spot> = claimed
            .files()
            .flat_map(|filed| {
                let shown = filed.shown();
                let declares = filed.claims.stated(Relation::Declares);
                declares
                    .filter(|claim| claim.object.kinded(Kind::Term).is_some())
                    .map(|claim| (&claim.object, Spot { path: Arc::clone(&shown), line: *claim.line.inner() }))
                    .collect::<Vec<_>>()
            })
            .collect();
        let inherent: BTreeMap<Vec<Step>, &Item> = defined
            .keys()
            .filter(|called| called.steps().iter().all(|step| step.kinded(Kind::Trait).is_none()))
            .map(|called| (CallCycles::inherent(called), *called))
            .collect();
        let calls = Edges::total(claimed.files().flat_map(|filed| {
            let calling = filed.claims.stated(Relation::Calls);
            calling
                .filter_map(|claim| {
                    let same = defined.get_key_value(&claim.object).map(|(called, _spot)| *called);
                    let called = same.or_else(|| inherent.get(&CallCycles::inherent(&claim.object)).copied())?;
                    Some(Edges::edge(&claim.subject, called))
                })
                .collect::<Vec<_>>()
        }));
        let reaches: BTreeMap<&&Item, BTreeSet<&&Item>> =
            calls.nodes().map(|node| (node, calls.reachable(calls.targets(node).into_iter().flatten()))).collect();
        let cycles: BTreeSet<BTreeSet<&&Item>> = reaches
            .iter()
            .filter(|(node, reached)| reached.contains(*node))
            .map(|(node, reached)| {
                let back = |other: &&&&Item| reaches.get(**other).is_some_and(|known| known.contains(*node));
                reached.iter().filter(back).copied().collect()
            })
            .collect();
        cycles
            .iter()
            .filter_map(|cycle| {
                let first = cycle.first()?;
                let spot = defined.get(**first)?;
                let named: Vec<String> = cycle.iter().map(|called| CallCycles::path(called)).collect();
                let calling = if named.len() == 1 { "calls itself" } else { "call each other" };
                let problem = format_args!("{} {calling}", named.join(", "));
                Some(Found::at(spot.line, problem, CallCycles::FIX).in_file(CallCycles::HEADLINE, &spot.path))
            })
            .collect()
    }
}

impl CallCycles<'_> {
    fn path(called: &Item) -> String {
        let steps = called.steps().iter().filter(|step| step.kinded(Kind::Module).is_none());
        let named = steps.filter(|step| step.kinded(Kind::Trait).is_none());
        named.map(Step::shown).collect::<Vec<&str>>().join("::")
    }
}
