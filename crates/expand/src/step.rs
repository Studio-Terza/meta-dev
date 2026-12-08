use std::iter;

use proc_macro2::{Ident, Span, TokenStream};
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{Data, DeriveInput, Error, ExprPath, Field, Fields, Token, Type};

use crate::{Expansion, Input};

#[derive(Debug)]
pub struct Step;

#[derive(Debug)]
struct Asked<'input> {
    field: &'input Ident,
    request: &'input Type,
    heard: Ident,
}

#[derive(Debug)]
enum Stated {
    Next(Box<Type>),
    By(ExprPath),
}

#[derive(Debug)]
struct Stepping {
    next: Type,
    by: ExprPath,
}

impl Step {
    const STATE: &'static str = "state";
    const ASKS: &'static str = "asks";
    const NEXT: &'static str = "Next";
    const BY: &'static str = "by";
    const UNMARKED: &'static str =
        "a state names where it goes and the step that takes it there: #[state(Next = Type, by = Host::step)]";
    const UNASKED: &'static str = "a state marks the fields it asks with #[asks], one at least";
    const UNNAMED: &'static str = "a state is a struct with named fields";

    fn asked(field: &Field) -> Option<Asked<'_>> {
        field.attrs.iter().find(|attribute| attribute.path().is_ident(Step::ASKS))?;
        let name = field.ident.as_ref()?;
        Some(Asked { field: name, request: &field.ty, heard: Ident::new(&format!("heard_{name}"), Span::mixed_site()) })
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

impl Parse for Stated {
    fn parse(input: ParseStream<'_>) -> syn::Result<Stated> {
        let key = input.parse::<Ident>()?;
        input.parse::<Token![=]>()?;
        if key == Step::NEXT {
            Ok(Stated::Next(Box::new(input.parse::<Type>()?)))
        } else if key == Step::BY {
            Ok(Stated::By(input.parse::<ExprPath>()?))
        } else {
            Err(Error::new(key.span(), Step::UNMARKED))
        }
    }
}

impl Stepping {
    fn read(input: &DeriveInput) -> syn::Result<Stepping> {
        let unmarked = || Error::new_spanned(&input.ident, Step::UNMARKED);
        let marked =
            input.attrs.iter().find(|attribute| attribute.path().is_ident(Step::STATE)).ok_or_else(unmarked)?;
        let said = marked.parse_args_with(Punctuated::<Stated, Token![,]>::parse_terminated)?;
        let next = said.iter().find_map(|each| match each {
            Stated::Next(next) => Some(next.as_ref().clone()),
            Stated::By(_) => None,
        });
        let by = said.into_iter().find_map(|each| match each {
            Stated::By(by) => Some(by),
            Stated::Next(_) => None,
        });
        Ok(Stepping { next: next.ok_or_else(unmarked)?, by: by.ok_or_else(unmarked)? })
    }
}

impl Expansion for Input<Step> {
    fn expansion(self) -> syn::Result<TokenStream> {
        let input = self.into_inner();
        let Stepping { next, by } = Stepping::read(&input)?;
        let named = match &input.data {
            Data::Struct(data) => match &data.fields {
                Fields::Named(named) => Ok(named),
                Fields::Unnamed(_) | Fields::Unit => Err(Error::new_spanned(&input.ident, Step::UNNAMED)),
            },
            Data::Enum(_) | Data::Union(_) => Err(Error::new_spanned(&input.ident, Step::UNNAMED)),
        }?;
        let asked: Vec<Asked<'_>> = named.named.iter().filter_map(Step::asked).collect();
        let requests: Vec<TokenStream> =
            asked.iter().map(|each| each.request).map(|request| quote!(#request)).collect();
        let cloned: Vec<TokenStream> = asked
            .iter()
            .map(|each| {
                let field = each.field;
                quote!(::core::clone::Clone::clone(&self.#field))
            })
            .collect();
        let heard: Vec<TokenStream> = asked.iter().map(|each| each.heard.clone()).map(|heard| quote!(#heard)).collect();
        let nested = |each: &[TokenStream], nesting: Nesting| {
            nesting.nested(each).ok_or_else(|| Error::new_spanned(&input.ident, Step::UNASKED))
        };
        let asks = nested(&requests, Nesting::Typed)?;
        let asking = nested(&cloned, Nesting::Valued)?;
        let answered = nested(&heard, Nesting::Valued)?;
        let name = &input.ident;
        let (implemented, arguments, bounds) = input.generics.split_for_impl();
        Ok(quote! {
            impl #implemented ::machine::State for #name #arguments #bounds {
                type Asks = #asks;
                type Next = #next;

                fn asks(&self) -> #asks {
                    #asking
                }

                fn next(self, #answered: <#asks as ::machine::Request>::Answer) -> #next {
                    #by(self, #(#heard),*)
                }
            }
        })
    }
}
