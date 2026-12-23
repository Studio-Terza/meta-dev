use proc_macro2::TokenStream;
use quote::quote;
use syn::{DeriveInput, Error, Result};

use crate::Expansion;

#[derive(Debug)]
pub struct Parsed;

impl Expansion for Parsed {
    fn expansion(input: DeriveInput) -> Result<TokenStream> {
        let name = &input.ident;
        match input.generics.params.first() {
            Some(parameter) => {
                Err(Error::new_spanned(parameter, "a Parsed type reads from text and has no parameters"))
            }
            None => Ok(quote! {
                impl<'arriving> ::serde::Deserialize<'arriving> for #name {
                    fn deserialize<Arriving: ::serde::Deserializer<'arriving>>(
                        arriving: Arriving,
                    ) -> ::core::result::Result<#name, Arriving::Error> {
                        let text = <::std::string::String as ::serde::Deserialize>::deserialize(arriving)?;
                        <#name as ::core::str::FromStr>::from_str(&text).map_err(::serde::de::Error::custom)
                    }
                }
            }),
        }
    }
}
