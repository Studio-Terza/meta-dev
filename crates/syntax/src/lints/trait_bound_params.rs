use std::collections::{BTreeMap, BTreeSet};
use std::iter;
use std::mem;
use std::sync::Arc;

use file_ports::Location;
use newtype::Wrapping;

use pipeline::{Edges, Measure};

use crate::claims::{Claim, Claimed, Claims, Item, Kind, Line, Relation, Step};
use crate::finding::{Finding, Findings, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::Lint;
use crate::model::{Block, Expr, ExprKind, Function, Held, Identity, Impl, Macro, MethodCall, Name, Token, Type};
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
        self.claimed.extend(receiver.map(Expr::id));
        self.found.extend(receiver.map(|_| Some(call.method().text())));
        Descent::Into
    }

    fn expr(&mut self, expr: Expr<'_>) -> Descent {
        let unclaimed = Some(expr).filter(|path| !self.claimed.contains(&path.id()));
        self.found.extend(unclaimed.and_then(|path| self.named(path)).map(|_| None));
        Descent::Into
    }

    fn macro_called(&mut self, invocation: Macro<'_>) -> Expanded {
        let (levels, name) = (invocation.tokens().levels(), self.name.text());
        let mentioned = levels.iter().flatten().find(|token| matches!(token, Token::Word(word) if *word == name));
        self.found.extend(mentioned.map(|_| None));
        Expanded::Nothing
    }
}

impl Hooks for TraitBoundParams<'_> {
    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        let colour = item.implemented().and_then(|path| path.names().next_back()).map(Name::text);
        let node = TraitBoundParams::named(item.ty());
        self.impls.push(Within { node, colour });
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
                    None => Item::of(Kind::Meta, &krate, &[TraitBoundParams::OPAQUE.to_owned()]),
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

    fn judged(claimed: &Claimed, _: &[Arc<Package>]) -> Vec<Finding> {
        TraitBoundParams::judging(claimed)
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
}

impl TraitBoundParams<'_> {
    const OPAQUE: &'static str = "used-whole";

    fn method(krate: &str, ty: &str, name: &str) -> Item {
        Item::stepped(krate, vec![Step::of(Kind::Type, ty), Step::of(Kind::Term, name)])
    }

    fn opaque(called: &Item) -> Option<Used> {
        called.named(TraitBoundParams::OPAQUE).map(|_whole| Used::Opaque)
    }

    fn bare(method: &Item) -> Vec<Step> {
        method.steps().iter().filter(|step| step.kinded(Kind::Trait).is_none()).cloned().collect()
    }

    fn colours<'claimed>(claimed: &'claimed Claimed, called: &Item) -> Option<BTreeSet<Option<&'claimed Step>>> {
        let declared = claimed.files().flat_map(|filed| {
            let declares = filed.claims.stated(Relation::Declares);
            declares
                .filter(|claim| claim.object.kinded(Kind::Term).is_some())
                .filter(|claim| TraitBoundParams::bare(&claim.object) == TraitBoundParams::bare(called))
                .map(|claim| claim.object.steps().iter().find_map(|step| step.kinded(Kind::Trait)))
                .collect::<Vec<Option<&Step>>>()
        });
        let traits: BTreeSet<Option<&Step>> = declared.collect();
        Some(traits).filter(|held| !held.is_empty() && !held.contains(&None))
    }

    fn judging(claimed: &Claimed) -> Vec<Finding> {
        let found = claimed.files().flat_map(|filed| {
            let shown = filed.shown();
            let calls = filed.claims.stated(Relation::Calls);
            let bound = calls.filter(|claim| claim.subject.kind() == Kind::Local).fold(
                BTreeMap::new(),
                |mut bound: BTreeMap<Bound<'_>, Vec<&Item>>, claim| {
                    bound.entry(Bound { param: &claim.subject, line: claim.line }).or_default().push(&claim.object);
                    bound
                },
            );
            bound
                .into_iter()
                .filter_map(|(param, called)| TraitBoundParams::only(claimed, &param, &called, &shown))
                .collect::<Vec<Finding>>()
        });
        found.collect()
    }

    fn only(claimed: &Claimed, param: &Bound<'_>, called: &[&Item], shown: &Arc<Location>) -> Option<Finding> {
        let whole = called.iter().find_map(|reached| TraitBoundParams::opaque(reached));
        match whole {
            Some(Used::Opaque) => None,
            None => Some(Used::Opaque),
        }?;
        let traits: Option<Vec<BTreeSet<Option<&Step>>>> =
            called.iter().map(|reached| TraitBoundParams::colours(claimed, reached)).collect();
        let shared = traits?.into_iter().reduce(|kept, next| kept.intersection(&next).copied().collect())?;
        let colour = shared.into_iter().flatten().next()?;
        let ty = param.param.steps().iter().find_map(|step| step.kinded(Kind::Type))?;
        let problem =
            format_args!("{}: {} is used only through {}'s methods", param.param.shown(), ty.shown(), colour.shown());
        let found = Found::at(*param.line.inner(), problem, TraitBoundParams::FIX);
        Some(found.in_file(TraitBoundParams::HEADLINE, shown))
    }
}
