use std::collections::{BTreeMap, BTreeSet};
use std::iter;
use std::mem;
use std::sync::Arc;

use file_ports::Location;
use newtype::Wrapping;

use pipeline::{Edges, Measure};

use crate::claims::{Claim, Claims, Item, Kind, Line, Mark, Relation, Step};
use crate::finding::{Finding, Findings, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::Lint;
use crate::model::{Block, Expr, ExprKind, Function, Held, Identity, Impl, Macro, MethodCall, Name, Token, Type};
use crate::resolved::{Id, Resolved};
use crate::source::Source;
use crate::workspace::Package;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Param {
    ty: String,
    name: String,
    path: Arc<Location>,
    line: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Called {
    ty: String,
    name: String,
}

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct BoundFacts {
        uses: Edges<Param, Option<String>>,
        colours: Edges<Called, Option<String>>,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Used {
    Opaque,
}

#[derive(Debug)]
struct Within {
    node: Option<String>,
    colour: Option<String>,
}

#[derive(Debug)]
struct Uses<'name> {
    name: Name<'name>,
    found: Vec<Option<String>>,
    claimed: Vec<Identity>,
}

#[derive(Debug)]
pub(crate) struct TraitBoundParams<'file> {
    source: &'file Source,
    impls: Vec<Within>,
    facts: BoundFacts,
}

impl TraitBoundParams<'_> {
    const FIX: &'static str = "take impl Trait or T: Trait, so the edge is the trait";

    fn named(written: Type<'_>) -> Option<String> {
        written.bare().path().and_then(|path| path.names().next_back()).map(Name::text)
    }
}

impl<'name> Uses<'name> {
    fn of<'expr>(&self, expr: Expr<'expr>) -> Option<Expr<'expr>> {
        let peeled = iter::successors(Some(expr), |layer| match layer.kind() {
            ExprKind::Paren(inner) => Some(inner),
            ExprKind::Reference(reference) => Some(reference.expr()),
            _ => None,
        });
        peeled.last().filter(|last| self.named(*last).is_some())
    }

    fn named<'expr>(&self, expr: Expr<'expr>) -> Option<Name<'expr>> {
        match expr.kind() {
            ExprKind::Path(path) => path.single().filter(|ident| *ident == self.name),
            _ => None,
        }
    }

    fn walked(name: Name<'name>, body: Option<Block<'_>>) -> Vec<Option<String>> {
        let mut uses = Uses { name, found: Vec::new(), claimed: Vec::new() };
        body.map_or_default(|block| uses.walked(block));
        uses.found
    }
}

impl Hooks for Uses<'_> {
    fn method_call(&mut self, call: MethodCall<'_>) -> Descent {
        let receiver = self.of(call.receiver());
        self.claimed.joining(Vec::from_iter(receiver.map(Expr::id)));
        self.found.joining(Vec::from_iter(receiver.map(|_| Some(call.method().text()))));
        Descent::Into
    }

    fn expr(&mut self, expr: Expr<'_>) -> Descent {
        let unclaimed = Some(expr).filter(|path| !self.claimed.contains(&path.id()));
        self.found.joining(Vec::from_iter(unclaimed.and_then(|path| self.named(path)).map(|_| None)));
        Descent::Into
    }

    fn macro_called(&mut self, invocation: Macro<'_>) -> Expanded {
        let (levels, name) = (invocation.tokens().levels(), self.name.text());
        let mentioned = levels.iter().flatten().find(|token| matches!(token, Token::Word(word) if *word == name));
        self.found.joining(Vec::from_iter(mentioned.map(|_| None)));
        Expanded::Nothing
    }
}

impl Hooks for TraitBoundParams<'_> {
    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        let colour = item.implemented().and_then(|path| path.names().next_back()).map(Name::text);
        let node = TraitBoundParams::named(item.ty());
        self.impls.joining(vec![Within { node, colour }]);
        Descent::Into
    }

    fn left_implementation(&mut self, _: Impl<'_>) {
        self.impls.pop();
    }

    fn function(&mut self, method: Function<'_>) -> Descent {
        let signature = method.signature();
        let within = self.impls.last().filter(|_| method.held() == Held::Member);
        let called = within.and_then(|open| open.node.clone()).map(|ty| {
            let colour = within.and_then(|open| open.colour.clone());
            Edges::edge(Called { ty, name: signature.name().text() }, colour)
        });
        let inherent = within.filter(|open| open.colour.is_none());
        let params = inherent.into_iter().flat_map(|_| signature.parameters());
        let uses = params.filter_map(|parameter| {
            let name = parameter.binding()?;
            let ty = TraitBoundParams::named(parameter.ty())?;
            let place = Arc::clone(self.source.shown());
            let param = Param { ty, name: name.text(), path: place, line: name.line() };
            let used = Uses::walked(name, method.body());
            Some(Edges::total(used.into_iter().map(|found| Edges::edge(param.clone(), found))))
        });
        let found = BoundFacts { uses: Edges::total(uses), colours: called.unwrap_or_default() };
        self.facts = mem::take(&mut self.facts).joined(found);
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Path
    }
}

impl<'file> Lint<'file> for TraitBoundParams<'file> {
    const HEADLINE: &'static str = "an edge that needs only a trait takes a generic: a parameter used only through one trait's methods is bounded by that trait";

    type Fact = Findings;

    fn new(source: &'file Source) -> TraitBoundParams<'file> {
        TraitBoundParams { source, impls: Vec::new(), facts: BoundFacts::default() }
    }

    fn fact(self, _: &'file Source) -> Findings {
        Findings::default()
    }

    fn claimed(&self, source: &'file Source) -> Claims {
        let krate = source.package().crate_name();
        let used = self.facts.uses.nodes().flat_map(|param| {
            let calls = self.facts.uses.targets(param).into_iter().flatten();
            calls.map(|called| {
                let reached = match called {
                    Some(name) => TraitBoundParams::method(&krate, &param.ty, name),
                    None => Item::marked(&krate, Mark::UsedWhole),
                };
                Claim::new(param.item(&krate), Relation::Calls, reached, param.line)
            })
        });
        let file = Item::file(&krate, source.shown());
        let coloured = self.facts.colours.nodes().flat_map(|called| {
            let traits = self.facts.colours.targets(called).into_iter().flatten();
            traits.map(|colour| {
                let ty = [Step::of(Kind::Type, &called.ty)];
                let shown = colour.iter().map(|named| Step::of(Kind::Trait, named));
                let named = [Step::of(Kind::Term, &called.name)];
                let method = Item::stepped(&krate, ty.into_iter().chain(shown).chain(named).collect());
                Claim::new(file.clone(), Relation::Declares, method, 0)
            })
        });
        Claims::of(used.chain(coloured))
    }

    fn judged(resolved: &Resolved, _: &[Arc<Package>]) -> Vec<Finding> {
        TraitBoundParams::judging(resolved)
    }
}

impl Param {
    fn item(&self, krate: &str) -> Item {
        Item::stepped(krate, vec![Step::of(Kind::Type, &self.ty), Step::of(Kind::Local, &self.name)])
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Bound<'claimed> {
    param: &'claimed Item,
    line: Line,
    file: Id,
}

#[derive(Debug)]
struct Judging<'claimed> {
    resolved: &'claimed Resolved<'claimed>,
    coloured: BTreeMap<Vec<Step>, BTreeSet<Option<&'claimed Step>>>,
}

impl TraitBoundParams<'_> {
    fn method(krate: &str, ty: &str, name: &str) -> Item {
        Item::stepped(krate, vec![Step::of(Kind::Type, ty), Step::of(Kind::Term, name)])
    }

    fn opaque(called: &Item) -> Option<Used> {
        called.holds(Mark::UsedWhole).map(|_whole| Used::Opaque)
    }

    fn bare(method: &Item) -> Vec<Step> {
        method.steps().iter().filter(|step| step.kinded(Kind::Trait).is_none()).cloned().collect()
    }

    fn judging(resolved: &Resolved) -> Vec<Finding> {
        let judging = Judging::of(resolved);
        let calls = resolved.stated(Relation::Calls);
        let calling = calls.filter(|row| resolved.item(row.subject).kind() == Kind::Local).map(|row| {
            let bound = Bound { param: resolved.item(row.subject), line: row.line, file: row.file };
            BTreeMap::from([(bound, vec![resolved.item(row.object)])])
        });
        let bound: BTreeMap<Bound<'_>, Vec<&Item>> = Measure::total(calling);
        let found = bound.into_iter().filter_map(|(param, called)| judging.only(&param, &called));
        found.collect()
    }
}

impl<'claimed> Judging<'claimed> {
    fn of(resolved: &'claimed Resolved) -> Judging<'claimed> {
        let stated = resolved.stated(Relation::Declares);
        let termed = stated.filter(|row| resolved.item(row.object).kinded(Kind::Term).is_some());
        let held = termed.map(|row| {
            let object = resolved.item(row.object);
            let colour = object.steps().iter().find_map(|step| step.kinded(Kind::Trait));
            BTreeMap::from([(TraitBoundParams::bare(object), BTreeSet::from([colour]))])
        });
        Judging { resolved, coloured: Measure::total(held) }
    }

    fn colours(&self, called: &Item) -> Option<&BTreeSet<Option<&'claimed Step>>> {
        let held = self.coloured.get(&TraitBoundParams::bare(called));
        held.filter(|traits| !traits.is_empty() && !traits.contains(&None))
    }

    fn only(&self, param: &Bound<'_>, called: &[&Item]) -> Option<Finding> {
        let whole = called.iter().find_map(|reached| TraitBoundParams::opaque(reached));
        match whole {
            Some(Used::Opaque) => None,
            None => Some(Used::Opaque),
        }?;
        let traits: Option<Vec<BTreeSet<Option<&Step>>>> =
            called.iter().map(|reached| self.colours(reached).cloned()).collect();
        let shared = traits?.into_iter().reduce(|kept, next| kept.intersection(&next).copied().collect())?;
        let colour = shared.into_iter().flatten().next()?;
        let ty = param.param.steps().iter().find_map(|step| step.kinded(Kind::Type))?;
        let problem =
            format_args!("{}: {} is used only through {}'s methods", param.param.shown(), ty.shown(), colour.shown());
        let found = Found::at(*param.line.inner(), problem, TraitBoundParams::FIX);
        Some(found.in_file(TraitBoundParams::HEADLINE, &self.resolved.filing(param.file).path))
    }
}
