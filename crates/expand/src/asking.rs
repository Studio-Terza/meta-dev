use std::iter;

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, Error, Field, Fields};

use crate::{Expansion, Input};

#[derive(Debug)]
pub struct Asking;

impl Asking {
    const ASKS: &'static str = "asks";
    const UNASKED: &'static str = "a state marks the fields it asks with #[asks], one at least";
    const UNNAMED: &'static str = "a state is a struct with named fields";

    fn asked(field: &Field) -> bool {
        field.attrs.iter().any(|attribute| attribute.path().is_ident(Asking::ASKS))
    }
}

#[derive(Clone, Copy, Debug)]
enum Nesting {
    Typed,
    Valued,
}

impl Nesting {
    fn nested(self, each: &[TokenStream]) -> Option<TokenStream> {
        let (last, rest) = each.split_last()?;
        let outward = iter::once(last.clone()).chain(rest.iter().rev().cloned());
        outward.reduce(|inner, first| match self {
            Nesting::Typed => quote!(::machine::Both<#first, #inner>),
            Nesting::Valued => quote!(::machine::Both(#first, #inner)),
        })
    }
}

impl Expansion for Input<Asking> {
    fn expansion(self) -> syn::Result<TokenStream> {
        let input = self.into_inner();
        let named = match &input.data {
            Data::Struct(data) => match &data.fields {
                Fields::Named(named) => Ok(named),
                Fields::Unnamed(_) | Fields::Unit => Err(Error::new_spanned(&input.ident, Asking::UNNAMED)),
            },
            Data::Enum(_) | Data::Union(_) => Err(Error::new_spanned(&input.ident, Asking::UNNAMED)),
        }?;
        let (requests, cloned): (Vec<TokenStream>, Vec<TokenStream>) = named
            .named
            .iter()
            .filter(|field| Asking::asked(field))
            .map(|field| {
                let (name, request) = (&field.ident, &field.ty);
                (quote!(#request), quote!(::core::clone::Clone::clone(&self.#name)))
            })
            .unzip();
        let nested = |each: &[TokenStream], nesting: Nesting| {
            nesting.nested(each).ok_or_else(|| Error::new_spanned(&input.ident, Asking::UNASKED))
        };
        let asks = nested(&requests, Nesting::Typed)?;
        let asking = nested(&cloned, Nesting::Valued)?;
        let name = &input.ident;
        let (implemented, arguments, bounds) = input.generics.split_for_impl();
        Ok(quote! {
            impl #implemented ::machine::Asking for #name #arguments #bounds {
                type Asks = #asks;

                fn asks(&self) -> #asks {
                    #asking
                }
            }
        })
    }
}
