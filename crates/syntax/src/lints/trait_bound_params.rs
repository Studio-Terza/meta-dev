use std::collections::BTreeSet;
use std::iter;
use std::mem;
use std::sync::Arc;

use file_ports::Location;

use pipeline::{Edges, Measure};

use crate::finding::{Finding, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::{Fact, Lint, Reads};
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

#[derive::hooked]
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

#[derive::hooked]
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
    const READS: Reads = Reads::All;

    type Fact = BoundFacts;

    fn new(source: &'file Source) -> TraitBoundParams<'file> {
        TraitBoundParams { source, impls: Vec::new(), facts: BoundFacts::default() }
    }

    fn fact(self, _: &'file Source) -> BoundFacts {
        self.facts
    }
}

impl Fact for BoundFacts {
    fn findings(self, _: &[Arc<Package>]) -> Vec<Finding> {
        let BoundFacts { uses, colours } = self;
        uses.nodes()
            .filter_map(|param| {
                let called: Option<BTreeSet<&String>> = uses.targets(param)?.iter().map(Option::as_ref).collect();
                let traits: Option<Vec<BTreeSet<Option<String>>>> = called?
                    .into_iter()
                    .map(|name| {
                        let named = Called { ty: param.ty.clone(), name: name.clone() };
                        colours.targets(&named).cloned().filter(|implemented| !implemented.contains(&None))
                    })
                    .collect();
                let shared = traits?.into_iter().reduce(|kept, next| kept.intersection(&next).cloned().collect())?;
                let colour = shared.into_iter().flatten().next()?;
                let problem = format_args!("{}: {} is used only through {colour}'s methods", param.name, param.ty);
                let found = Found::at(param.line, problem, TraitBoundParams::FIX);
                Some(found.in_file(TraitBoundParams::HEADLINE, &param.path))
            })
            .collect()
    }
}
