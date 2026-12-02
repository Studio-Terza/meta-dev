use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::punctuated::Punctuated;
use syn::{Attribute, Error, Expr, ExprPath, MetaNameValue, Token};

use crate::{Expansion, Input};

#[derive(Debug)]
pub struct Edge;

#[derive(Debug)]
struct Declared {
    from: Option<ExprPath>,
    on: ExprPath,
    to: Option<ExprPath>,
    by: ExprPath,
}

impl Edge {
    const ATTRIBUTE: &'static str = "edge";

    fn declared(attribute: &Attribute) -> syn::Result<Declared> {
        let pairs = attribute.parse_args_with(Punctuated::<MetaNameValue, Token![,]>::parse_terminated)?;
        let named = |wanted: &str| {
            pairs.iter().filter(|pair| pair.path.is_ident(wanted)).find_map(|pair| match &pair.value {
                Expr::Path(path) => Some(path.clone()),
                _ => None,
            })
        };
        let needed = |wanted: &str| {
            named(wanted).ok_or_else(|| Error::new_spanned(attribute, format!("an edge names `{wanted} = ...`")))
        };
        Ok(Declared { from: named("from"), on: needed("on")?, to: named("to"), by: needed("by")? })
    }
}

impl Expansion for Input<Edge> {
    fn expansion(self) -> syn::Result<TokenStream> {
        let input = self.into_inner();
        let name = &input.ident;
        let own = quote!(#name);
        let edges =
            input.attrs.iter().filter(|attribute| attribute.path().is_ident(Edge::ATTRIBUTE)).map(|attribute| {
                let Declared { from, on, to, by } = Edge::declared(attribute)?;
                let source = from.map_or_else(|| own.clone(), |path| path.to_token_stream());
                let target = to.map_or_else(|| own.clone(), |path| path.to_token_stream());
                let looped = source.to_string() == target.to_string();
                let edge = quote! {
                    impl ::machine::Edge<#on> for #source {
                        type Next = #target;

                        fn take(self, input: #on) -> #target {
                            #by(self, input)
                        }
                    }
                };
                (!looped).then_some(edge).ok_or_else(|| {
                    Error::new_spanned(
                        attribute,
                        "an edge joins two different states; Next = Self is the node's algebra",
                    )
                })
            });
        edges.collect::<syn::Result<TokenStream>>()
    }
}
