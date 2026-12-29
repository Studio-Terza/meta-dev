use proc_macro2::{Ident, TokenStream};
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{Attribute, DeriveInput, Error, ExprPath, Token, Type};

use crate::{Expansion, Input};

#[derive(Debug)]
pub struct Edge;

#[derive(Debug)]
enum Clause {
    From(Type),
    On(Type),
    To(Type),
    By(ExprPath),
}

#[derive(Debug, Default)]
struct Clauses {
    from: Option<Type>,
    on: Option<Type>,
    to: Option<Type>,
    by: Option<ExprPath>,
}

impl Edge {
    const ATTRIBUTE: &'static str = "edge";
    const UNDECLARED: &'static str = "an edge names `on = Input` and `by = function`, and may name `from` and `to`";
    const LOOPED: &'static str = "an edge joins two different states; Next = Self is the node's algebra";
}

impl Expansion for Input<Edge> {
    fn expansion(self) -> syn::Result<TokenStream> {
        let input = self.into_inner();
        input
            .attrs
            .iter()
            .filter(|attribute| attribute.path().is_ident(Edge::ATTRIBUTE))
            .map(|attribute| Clauses::read(attribute)?.joining(&input, attribute))
            .collect()
    }
}

impl Clauses {
    const FROM: &'static str = "from";
    const ON: &'static str = "on";
    const TO: &'static str = "to";
    const BY: &'static str = "by";
    const UNKNOWN: &'static str = "a machine attribute names from, on, to and by";

    fn read(attribute: &Attribute) -> syn::Result<Clauses> {
        let clauses = attribute.parse_args_with(Punctuated::<Clause, Token![,]>::parse_terminated)?;
        Ok(clauses.into_iter().map(Clauses::from).reduce(Clauses::joined).unwrap_or_default())
    }

    fn joined(self, later: Clauses) -> Clauses {
        Clauses {
            from: later.from.or(self.from),
            on: later.on.or(self.on),
            to: later.to.or(self.to),
            by: later.by.or(self.by),
        }
    }

    fn joining(self, state: &DeriveInput, attribute: &Attribute) -> syn::Result<TokenStream> {
        let Clauses { from, on, to, by } = self;
        let name = &state.ident;
        let (implemented, arguments, bounds) = state.generics.split_for_impl();
        let own = quote!(#name #arguments);
        let (input_type, step) = on.zip(by).ok_or_else(|| Error::new_spanned(attribute, Edge::UNDECLARED))?;
        let source = from.map_or_else(|| own.clone(), |written| written.to_token_stream());
        let target = to.map_or_else(|| own.clone(), |written| written.to_token_stream());
        let looped = source.to_string() == target.to_string();
        let edge = quote! {
            impl #implemented ::machine::Edge<#input_type> for #source #bounds {
                type Next = #target;

                fn take(self, input: #input_type) -> #target {
                    #step(self, input)
                }
            }
        };
        (!looped).then_some(edge).ok_or_else(|| Error::new_spanned(attribute, Edge::LOOPED))
    }
}

impl From<Clause> for Clauses {
    fn from(clause: Clause) -> Clauses {
        let empty = Clauses::default();
        match clause {
            Clause::From(from) => Clauses { from: Some(from), ..empty },
            Clause::On(on) => Clauses { on: Some(on), ..empty },
            Clause::To(to) => Clauses { to: Some(to), ..empty },
            Clause::By(by) => Clauses { by: Some(by), ..empty },
        }
    }
}

impl Parse for Clause {
    fn parse(input: ParseStream<'_>) -> syn::Result<Clause> {
        let name: Ident = input.parse()?;
        input.parse::<Token![=]>()?;
        if name == Clauses::FROM {
            input.parse().map(Clause::From)
        } else if name == Clauses::ON {
            input.parse().map(Clause::On)
        } else if name == Clauses::TO {
            input.parse().map(Clause::To)
        } else if name == Clauses::BY {
            input.parse().map(Clause::By)
        } else {
            Err(Error::new_spanned(name, Clauses::UNKNOWN))
        }
    }
}
