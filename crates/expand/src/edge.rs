use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::Error;

use crate::clause::{Clauses, Step};
use crate::{Expansion, Input};

#[derive(Debug)]
pub struct Edge;

impl Edge {
    const ATTRIBUTE: &'static str = "edge";
    const UNDECLARED: &'static str = "an edge names `on = Input` and `by = function`, or `lent = function` for one that borrows its input, and may name `from` and `to`";
    const LOOPED: &'static str = "an edge joins two different states; Next = Self is the node's algebra";
}

impl Expansion for Input<Edge> {
    fn expansion(self) -> syn::Result<TokenStream> {
        let input = self.into_inner();
        let name = &input.ident;
        let (implemented, arguments, bounds) = input.generics.split_for_impl();
        let own = quote!(#name #arguments);
        let edges =
            input.attrs.iter().filter(|attribute| attribute.path().is_ident(Edge::ATTRIBUTE)).map(|attribute| {
                let Clauses { from, on, to, by } = Clauses::read(attribute)?;
                let (input_type, step) = on.zip(by).ok_or_else(|| Error::new_spanned(attribute, Edge::UNDECLARED))?;
                let source = from.map_or_else(|| own.clone(), |written| written.to_token_stream());
                let target = to.map_or_else(|| own.clone(), |written| written.to_token_stream());
                let looped = source.to_string() == target.to_string();
                let called = match step {
                    Step::By(taking) => quote!(#taking(self, input)),
                    Step::Lent(lent) => quote!(#lent(self, &input)),
                };
                let edge = quote! {
                    impl #implemented ::machine::Edge<#input_type> for #source #bounds {
                        type Next = #target;

                        fn take(self, input: #input_type) -> #target {
                            #called
                        }
                    }
                };
                (!looped).then_some(edge).ok_or_else(|| Error::new_spanned(attribute, Edge::LOOPED))
            });
        edges.collect::<syn::Result<TokenStream>>()
    }
}
