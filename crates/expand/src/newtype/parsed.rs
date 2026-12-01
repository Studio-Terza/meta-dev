use proc_macro2::TokenStream;
use quote::quote;
use syn::Error;

use crate::{Expansion, Input};

#[derive(Debug)]
pub struct Parsed;

impl Expansion for Input<Parsed> {
    fn expansion(self) -> syn::Result<TokenStream> {
        let input = self.into_inner();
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
