use file_ports::Text;
use proc_macro2::{Ident, TokenStream};
use quote::{ToTokens, quote};
use syn::ext::IdentExt;
use syn::parse::{Parse, ParseStream};
use syn::{Error, Token, parse_str};

use crate::named::Named;
use crate::refused::Refused;
use crate::store::cache::{Described, Nullable, Storage};
use crate::typed::Typed;
use crate::written::Written;

#[derive(Debug)]
struct ColumnName {
    name: Named,
    nullable: Option<Nullable>,
    overridden: Option<Typed>,
}

#[derive(Debug)]
pub(crate) struct Columned {
    name: Named,
    column: Written,
}

#[derive(Debug, thiserror::Error)]
enum Refusal {
    #[error(
        "column {0} is described with a type that maps to no Rust type; name its type, as in \"{0}!: ::file_ports::Text\""
    )]
    Unmapped(Text),
}

impl TryFrom<&Described> for Columned {
    type Error = Refused;

    fn try_from(described: &Described) -> Result<Columned, Refused> {
        let ColumnName { name, nullable, overridden } = parse_str(described.name.as_ref())?;
        let base = match (overridden, described.storage) {
            (Some(overriding), _) => Ok(quote!(#overriding)),
            (None, Storage::Integer) => Ok(quote!(::store_ports::Integer)),
            (None, Storage::Text) => Ok(quote!(::file_ports::Text)),
            (None, Storage::Unmapped) => Err(Refused::at(&name, Refusal::Unmapped(described.name.clone()))),
        }?;
        let column = match nullable.unwrap_or(described.nullable) {
            Nullable::Never => base,
            Nullable::Possible => quote!(::core::option::Option<#base>),
        };
        Ok(Columned { name, column: column.into() })
    }
}

impl Parse for ColumnName {
    fn parse(input: ParseStream<'_>) -> Result<ColumnName, Error> {
        let name = Named::from(Ident::parse_any(input)?);
        let present = input.parse::<Option<Token![!]>>()?.map(|_bang| Nullable::Never);
        let nullable = input.parse::<Option<Token![?]>>()?.map(|_question| Nullable::Possible).or(present);
        let overridden = input.parse::<Option<Token![:]>>()?.map(|_colon| input.parse()).transpose()?;
        Ok(ColumnName { name, nullable, overridden })
    }
}

impl ToTokens for Columned {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Columned { name, column } = self;
        let written = quote! {
            #name: ::core::convert::Into::into(<#column as ::store_ports::Raw>::read(values.taken()?)?),
        };
        written.to_tokens(tokens);
    }
}
