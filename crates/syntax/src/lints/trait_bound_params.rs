use std::collections::BTreeSet;
use std::iter;
use std::mem;
use std::path::Path;
use std::sync::Arc;

use pipeline::{Edges, Measure};
use proc_macro2::{Ident, TokenStream, TokenTree};
use syn::visit::Visit;
use syn::{Expr, ExprField, ExprMethodCall, ExprPath, FnArg, ImplItemFn, ItemImpl, Macro, Pat, Type};

use crate::finding::{Finding, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::{Fact, Lint, Reads};
use crate::source::Source;
use crate::tokens::Tokens;
use crate::workspace::Package;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Param {
    ty: String,
    name: String,
    path: Arc<Path>,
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
struct Impl {
    node: Option<String>,
    colour: Option<String>,
}

#[derive(Debug)]
struct Uses<'name> {
    name: &'name Ident,
    found: Vec<Option<String>>,
}

#[derive(Debug)]
pub(crate) struct TraitBoundParams<'file> {
    source: &'file Source,
    impls: Vec<Impl>,
    facts: BoundFacts,
}

impl TraitBoundParams<'_> {
    const FIX: &'static str = "take impl Trait or T: Trait, so the edge is the trait";

    fn named(written: &Type) -> Option<String> {
        match Tokens::bare(written) {
            Type::Path(path) => path.path.segments.last().map(|segment| segment.ident.to_string()),
            _ => None,
        }
    }
}

impl Uses<'_> {
    fn of<'expr>(&self, expr: &'expr Expr) -> Option<&'expr Ident> {
        let peeled = iter::successors(Some(expr), |layer| match layer {
            Expr::Paren(paren) => Some(&*paren.expr),
            Expr::Reference(reference) => Some(&*reference.expr),
            _ => None,
        });
        match peeled.last()? {
            Expr::Path(path) => path.path.get_ident().filter(|ident| *ident == self.name),
            _ => None,
        }
    }

    fn mentioned(&self, tokens: TokenStream) -> Option<Ident> {
        Tokens::streams(tokens).into_iter().flatten().find_map(|tree| match tree {
            TokenTree::Ident(ident) => Some(ident).filter(|found| found == self.name),
            TokenTree::Group(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => None,
        })
    }
}

impl<'ast> Visit<'ast> for Uses<'_> {
    fn visit_expr_method_call(&mut self, call: &'ast ExprMethodCall) {
        let found = self.of(&call.receiver).map(|_| Some(call.method.to_string()));
        let unmatched = found.is_none().then_some(&*call.receiver);
        self.found.extend(found);
        unmatched.into_iter().chain(&call.args).for_each(|expr| self.visit_expr(expr));
    }

    fn visit_expr_field(&mut self, field: &'ast ExprField) {
        let found = self.of(&field.base).map(|_| None);
        let unmatched = found.is_none().then_some(&*field.base);
        self.found.extend(found);
        unmatched.map_or_default(|base| self.visit_expr(base));
    }

    fn visit_expr_path(&mut self, path: &'ast ExprPath) {
        self.found.extend(path.path.get_ident().filter(|ident| *ident == self.name).map(|_| None));
    }

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        self.found.extend(self.mentioned(invocation.tokens.clone()).map(|_| None));
    }
}

#[derive::hooked]
impl Hooks for TraitBoundParams<'_> {
    fn item_impl(&mut self, item: &ItemImpl) -> Descent {
        let colour = item.trait_.as_ref().and_then(|(_, path, _)| path.segments.last());
        let node = TraitBoundParams::named(&item.self_ty);
        self.impls.push(Impl { node, colour: colour.map(|last| last.ident.to_string()) });
        Descent::Into
    }

    fn left_item_impl(&mut self, _: &ItemImpl) {
        self.impls.pop();
    }

    fn impl_item_fn(&mut self, method: &ImplItemFn) -> Descent {
        let within = self.impls.last();
        let called = within.and_then(|open| open.node.clone()).map(|ty| {
            let colour = within.and_then(|open| open.colour.clone());
            Edges::edge(Called { ty, name: method.sig.ident.to_string() }, colour)
        });
        let inherent = within.filter(|open| open.colour.is_none());
        let params = inherent.into_iter().flat_map(|_| &method.sig.inputs).filter_map(|argument| match argument {
            FnArg::Typed(typed) => match &*typed.pat {
                Pat::Ident(bound) => TraitBoundParams::named(&typed.ty).map(|ty| (&bound.ident, ty)),
                _ => None,
            },
            FnArg::Receiver(_) => None,
        });
        let uses = params.map(|(name, ty)| {
            let mut uses = Uses { name, found: Vec::new() };
            uses.visit_block(&method.block);
            let place = Arc::clone(self.source.shown());
            let param = Param { ty, name: name.to_string(), path: place, line: name.span().start().line };
            Edges::total(uses.found.into_iter().map(|found| Edges::edge(param.clone(), found)))
        });
        let found = BoundFacts { uses: Edges::total(uses), colours: called.unwrap_or_default() };
        self.facts = mem::take(&mut self.facts).joined(found);
        Descent::Into
    }

    fn macro_called(&mut self, _: &Macro) -> Expanded {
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
