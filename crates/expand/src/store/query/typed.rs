use proc_macro2::{Ident, Span, TokenStream};
use quote::{ToTokens, quote};
use syn::ext::IdentExt;
use syn::parse::{Parse, ParseStream};
use syn::{Error, Result, Token, Type, parse_quote, parse_str};

use crate::store::cache::{Described, Nullable};

#[derive(Debug)]
struct ColumnName {
    ident: Ident,
    nullability: Nullability,
    overridden: Option<Type>,
}

#[derive(Clone, Copy, Debug)]
enum Nullability {
    Described,
    Present,
    Nullable,
}

#[derive(Clone, Copy, Debug)]
enum Presence {
    Always,
    Maybe,
}

#[derive(Debug)]
pub struct Typed {
    ident: Ident,
    column: Type,
}

#[derive(Debug, thiserror::Error)]
#[error("column {0} is described with a type that maps to no Rust type; name its type, as in \"{0}!: String\"")]
struct Unmapped(Ident);

impl Typed {
    pub fn described(described: &Described, span: Span) -> Result<Typed> {
        let read = parse_str::<ColumnName>(described.as_ref().as_ref());
        let ColumnName { ident, nullability, overridden } = read.map_err(|why| Error::new(span, why))?;
        let spelled = described.storage().spelled().map(parse_str::<Type>).transpose()?;
        let base = overridden.or(spelled).ok_or_else(|| Error::new(span, Unmapped(ident.clone())))?;
        Ok(Typed { ident, column: nullability.presence(described).wrapped(base) })
    }
}

impl Nullability {
    fn presence(self, described: &Described) -> Presence {
        match self {
            Nullability::Present => Presence::Always,
            Nullability::Nullable => Presence::Maybe,
            Nullability::Described => described.made(|nullable| match nullable {
                Nullable::Never => Presence::Always,
                Nullable::Possible => Presence::Maybe,
            }),
        }
    }

    fn parsed(input: ParseStream<'_>) -> Result<Nullability> {
        let present = input.parse::<Option<Token![!]>>()?.map(|_bang| Nullability::Present);
        let nullable = input.parse::<Option<Token![?]>>()?.map(|_question| Nullability::Nullable);
        Ok(present.or(nullable).unwrap_or(Nullability::Described))
    }
}

impl Parse for ColumnName {
    fn parse(input: ParseStream<'_>) -> Result<ColumnName> {
        let ident = Ident::parse_any(input)?;
        let nullability = Nullability::parsed(input)?;
        let overridden = input.parse::<Option<Token![:]>>()?.map(|_colon| input.parse::<Type>()).transpose()?;
        Ok(ColumnName { ident, nullability, overridden })
    }
}

impl Presence {
    fn wrapped(self, base: Type) -> Type {
        match self {
            Presence::Always => base,
            Presence::Maybe => parse_quote!(::core::option::Option<#base>),
        }
    }
}

impl ToTokens for Typed {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Typed { ident, column } = self;
        let decoded = quote!(::store_ports::FromValue);
        let written = quote! {
            #tokens
            #ident: ::core::convert::Into::into(<#column as #decoded>::from_value(values.taken()?)?),
        };
        *tokens = written;
    }
}
