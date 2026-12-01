use std::collections::BTreeSet;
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
use crate::workspace::Package;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Param {
    ty: String,
    name: String,
    path: Arc<Path>,
    line: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Use {
    Method(String),
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Implemented {
    name: String,
    colour: Option<String>,
}

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct BoundFacts {
        uses: Edges<Param, Use>,
        methods: Edges<String, Implemented>,
    }
}

#[derive(Debug)]
struct Uses<'name> {
    name: &'name Ident,
    found: Vec<Use>,
}

#[derive(Debug)]
pub(crate) struct TraitBoundParams<'file> {
    source: &'file Source,
    impls: Vec<Option<String>>,
    facts: BoundFacts,
}

impl TraitBoundParams<'_> {
    const FIX: &'static str = "take impl Trait or T: Trait, so the edge is the trait";

    fn named(written: &Type) -> Option<&Ident> {
        match written {
            Type::Reference(reference) => TraitBoundParams::named(&reference.elem),
            Type::Path(path) => path.path.segments.last().map(|segment| &segment.ident),
            _ => None,
        }
    }
}

impl Uses<'_> {
    fn of<'expr>(&self, expr: &'expr Expr) -> Option<&'expr Ident> {
        match expr {
            Expr::Path(path) => path.path.get_ident().filter(|ident| *ident == self.name),
            Expr::Paren(paren) => self.of(&paren.expr),
            Expr::Reference(reference) => self.of(&reference.expr),
            _ => None,
        }
    }

    fn mentioned(&self, tokens: TokenStream) -> Option<Ident> {
        tokens.into_iter().find_map(|tree| match tree {
            TokenTree::Ident(ident) => Some(ident).filter(|ident| ident == self.name),
            TokenTree::Group(group) => self.mentioned(group.stream()),
            TokenTree::Punct(_) | TokenTree::Literal(_) => None,
        })
    }
}

impl<'ast> Visit<'ast> for Uses<'_> {
    fn visit_expr_method_call(&mut self, call: &'ast ExprMethodCall) {
        let found = self.of(&call.receiver).map(|_| Use::Method(call.method.to_string()));
        let unmatched = Some(&*call.receiver).filter(|_| found.is_none());
        self.found.extend(found);
        unmatched.into_iter().chain(&call.args).for_each(|expr| self.visit_expr(expr));
    }

    fn visit_expr_field(&mut self, field: &'ast ExprField) {
        let found = self.of(&field.base).map(|_| Use::Other);
        let unmatched = Some(&*field.base).filter(|_| found.is_none());
        self.found.extend(found);
        unmatched.into_iter().for_each(|base| self.visit_expr(base));
    }

    fn visit_expr_path(&mut self, path: &'ast ExprPath) {
        self.found.extend(path.path.get_ident().filter(|ident| *ident == self.name).map(|_| Use::Other));
    }

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        self.found.extend(self.mentioned(invocation.tokens.clone()).map(|_| Use::Other));
    }
}

impl Hooks for TraitBoundParams<'_> {
    fn item_impl(&mut self, item: &ItemImpl) -> Descent {
        let colour =
            item.trait_.as_ref().and_then(|(_, path, _)| path.segments.last()).map(|last| last.ident.to_string());
        let node = TraitBoundParams::named(&item.self_ty).map(ToString::to_string);
        let methods = node.iter().flat_map(|ty| {
            item.items.iter().filter_map(|member| match member {
                syn::ImplItem::Fn(method) => {
                    let implemented = Implemented { name: method.sig.ident.to_string(), colour: colour.clone() };
                    Some(Edges::edge(ty.clone(), implemented))
                }
                _ => None,
            })
        });
        self.facts.methods = std::mem::take(&mut self.facts.methods).joined(Edges::total(methods));
        self.impls.push(colour);
        Descent::Into
    }

    fn left_item_impl(&mut self, _: &ItemImpl) {
        self.impls.pop();
    }

    fn impl_item_fn(&mut self, method: &ImplItemFn) -> Descent {
        let inherent = self.impls.last().filter(|colour| colour.is_none());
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
            let param = Param {
                ty: ty.to_string(),
                name: name.to_string(),
                path: Arc::clone(self.source.shown()),
                line: name.span().start().line,
            };
            Edges::total(uses.found.into_iter().map(|found| Edges::edge(param.clone(), found)))
        });
        self.facts.uses = std::mem::take(&mut self.facts.uses).joined(Edges::total(uses));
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
        let BoundFacts { uses, methods } = self;
        uses.nodes()
            .filter_map(|param| {
                let implemented = methods.targets(&param.ty)?;
                let called: Option<BTreeSet<&String>> = uses
                    .targets(param)?
                    .iter()
                    .map(|found| match found {
                        Use::Method(name) => Some(name),
                        Use::Other => None,
                    })
                    .collect();
                let colours = |name: &&String| -> BTreeSet<Option<&String>> {
                    implemented
                        .iter()
                        .filter(|method| method.name == **name)
                        .map(|method| method.colour.as_ref())
                        .collect()
                };
                let sets: Vec<BTreeSet<Option<&String>>> = called?.iter().map(colours).collect();
                let inherent = sets.iter().find(|set| set.contains(&None)).map(|_| ());
                let shared = sets.into_iter().reduce(|kept, next| kept.intersection(&next).copied().collect())?;
                let colour = shared.into_iter().flatten().next().filter(|_| inherent.is_none())?;
                let problem = format_args!("{}: {} is used only through {colour}'s methods", param.name, param.ty);
                Some(
                    Found::at(param.line, problem, TraitBoundParams::FIX)
                        .in_file(TraitBoundParams::HEADLINE, &param.path),
                )
            })
            .collect()
    }
}
