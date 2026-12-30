use proc_macro2::{Ident, Span, TokenStream};
use quote::{ToTokens, quote};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer};
use syn::ext::IdentExt;
use syn::parse::{Parse, ParseStream};
use syn::{Token, Type};

use crate::store::cache::Described;

#[derive(Debug)]
pub struct ColumnName {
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
    pub fn described(described: &Described<ColumnName>, span: Span) -> syn::Result<Typed> {
        let ColumnName { ident, nullability, overridden } = described.as_ref();
        let base =
            overridden.clone().or(described.ty()).ok_or_else(|| syn::Error::new(span, Unmapped(ident.clone())))?;
        let presence = nullability.presence(described);
        Ok(Typed { ident: ident.clone(), column: presence.wrapped(base) })
    }
}

impl Nullability {
    fn presence(self, described: &Described<ColumnName>) -> Presence {
        match self {
            Nullability::Present => Presence::Always,
            Nullability::Nullable => Presence::Maybe,
            Nullability::Described => described.possible().map_or(Presence::Always, |_possible| Presence::Maybe),
        }
    }

    fn parsed(input: ParseStream<'_>) -> syn::Result<Nullability> {
        let present = input.parse::<Option<Token![!]>>()?.map(|_bang| Nullability::Present);
        let nullable = input.parse::<Option<Token![?]>>()?.map(|_question| Nullability::Nullable);
        Ok(present.or(nullable).unwrap_or(Nullability::Described))
    }
}

impl Parse for ColumnName {
    fn parse(input: ParseStream<'_>) -> syn::Result<ColumnName> {
        let ident = Ident::parse_any(input)?;
        let nullability = Nullability::parsed(input)?;
        let overridden = input.parse::<Option<Token![:]>>()?.map(|_colon| input.parse::<Type>()).transpose()?;
        Ok(ColumnName { ident, nullability, overridden })
    }
}

impl<'arriving> Deserialize<'arriving> for ColumnName {
    fn deserialize<Arriving: Deserializer<'arriving>>(arriving: Arriving) -> Result<ColumnName, Arriving::Error> {
        syn::parse_str(&String::deserialize(arriving)?).map_err(Arriving::Error::custom)
    }
}

impl Presence {
    fn wrapped(self, base: Type) -> Type {
        match self {
            Presence::Always => base,
            Presence::Maybe => syn::parse_quote!(::core::option::Option<#base>),
        }
    }
}

impl ToTokens for Typed {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Typed { ident, column } = self;
        let written = quote! {
            #tokens
            #ident: ::core::convert::Into::into(values.taken::<#column>()?),
        };
        *tokens = written;
    }
}
