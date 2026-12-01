use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use pipeline::{Edges, Measure};
use proc_macro2::{Group, TokenStream, TokenTree};
use quote::ToTokens;
use syn::{FnArg, ImplItemFn, ItemImpl, Macro, ReturnType, Type};

use crate::finding::{Finding, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::{Fact, Lint, Reads};
use crate::source::Source;
use crate::workspace::Package;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Receiver {
    Consumed,
    Observed,
    Transitioned,
    Detached,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Shape {
    root: Arc<Path>,
    node: String,
    receiver: Receiver,
    taken: Vec<String>,
    returned: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Method {
    colour: Option<String>,
    name: String,
    path: Arc<Path>,
    line: usize,
}

#[derive(Debug)]
struct Impl {
    node: TokenStream,
    colour: Option<String>,
}

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct EdgeFacts(Edges<Shape, Method>);
}

#[derive(Debug)]
pub(crate) struct OneEdge<'file> {
    source: &'file Source,
    impls: Vec<Impl>,
    edges: EdgeFacts,
}

impl Receiver {
    fn of(argument: Option<&FnArg>) -> Receiver {
        match argument {
            Some(FnArg::Receiver(receiver)) => match (&receiver.reference, &receiver.mutability) {
                (None, _) => Receiver::Consumed,
                (Some(_), None) => Receiver::Observed,
                (Some(_), Some(_)) => Receiver::Transitioned,
            },
            Some(FnArg::Typed(_)) | None => Receiver::Detached,
        }
    }
}

impl Impl {
    const SELF: &'static str = "Self";

    fn written(&self, tokens: TokenStream) -> TokenStream {
        tokens
            .into_iter()
            .flat_map(|tree| match tree {
                TokenTree::Ident(ident) if ident == Impl::SELF => self.node.clone(),
                TokenTree::Group(group) => {
                    TokenTree::Group(Group::new(group.delimiter(), self.written(group.stream()))).into()
                }
                TokenTree::Ident(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => tree.into(),
            })
            .collect()
    }

    fn bare(written: &Type) -> &Type {
        match written {
            Type::Reference(reference) => Impl::bare(&reference.elem),
            _ => written,
        }
    }
}

impl Hooks for OneEdge<'_> {
    fn item_impl(&mut self, item: &ItemImpl) -> Descent {
        let colour = item.trait_.as_ref().map(|(_, path, _)| path.to_token_stream().to_string());
        self.impls.push(Impl { node: Impl::bare(&item.self_ty).to_token_stream(), colour });
        Descent::Into
    }

    fn left_item_impl(&mut self, _: &ItemImpl) {
        self.impls.pop();
    }

    fn impl_item_fn(&mut self, method: &ImplItemFn) -> Descent {
        let signature = &method.sig;
        let edge = self.impls.last().map(|within| {
            let typed = signature.inputs.iter().filter_map(|argument| match argument {
                FnArg::Typed(typed) => Some(within.written(typed.ty.to_token_stream()).to_string()),
                FnArg::Receiver(_) => None,
            });
            let returned = match &signature.output {
                ReturnType::Type(_, returned) => within.written(returned.to_token_stream()).to_string(),
                ReturnType::Default => String::new(),
            };
            let shape = Shape {
                root: Arc::clone(self.source.module().crate_root()),
                node: within.node.to_string(),
                receiver: Receiver::of(signature.inputs.first()),
                taken: typed.collect(),
                returned,
            };
            let place = Method {
                colour: within.colour.clone(),
                name: signature.ident.to_string(),
                path: Arc::clone(self.source.shown()),
                line: signature.ident.span().start().line,
            };
            EdgeFacts(Edges::edge(shape, place))
        });
        self.edges = std::mem::take(&mut self.edges).joined(edge.unwrap_or_default());
        Descent::Into
    }

    fn macro_called(&mut self, _: &Macro) -> Expanded {
        Expanded::Path
    }
}

impl<'file> Lint<'file> for OneEdge<'file> {
    const HEADLINE: &'static str = "one edge between two nodes: a type has at most one method of each shape";
    const READS: Reads = Reads::All;

    type Fact = EdgeFacts;

    fn new(source: &'file Source) -> OneEdge<'file> {
        OneEdge { source, impls: Vec::new(), edges: EdgeFacts::default() }
    }

    fn fact(self, _: &'file Source) -> EdgeFacts {
        self.edges
    }
}

impl Fact for EdgeFacts {
    fn findings(self, _: &[Arc<Package>]) -> Vec<Finding> {
        let crowded = self.0.crowded();
        crowded
            .nodes()
            .filter_map(|shape| crowded.targets(shape).map(|methods| (shape, methods)))
            .filter(|(_, methods)| {
                methods.iter().filter_map(|method| method.colour.as_ref()).collect::<BTreeSet<_>>().len()
                    < methods.len()
            })
            .filter_map(|(shape, methods)| {
                let named: Vec<String> = methods
                    .iter()
                    .map(|method| {
                        let colour = method.colour.as_deref().unwrap_or("inherent");
                        format!("{colour} {} at {}:{}", method.name, method.path.display(), method.line)
                    })
                    .collect();
                methods.first().map(|first| {
                    let problem =
                        format_args!("{} has {} edges of one shape: {}", shape.node, methods.len(), named.join(", "));
                    Found::at(first.line, problem, OneEdge::FIX).in_file(OneEdge::HEADLINE, &first.path)
                })
            })
            .collect()
    }
}

impl OneEdge<'_> {
    const FIX: &'static str = "keep one method per shape: merge them, or name what differs in a type or a trait";
}
