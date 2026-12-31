use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream};
use syn::{DeriveInput, Ident};

#[derive(Debug)]
pub struct Parsed {
    ident: Ident,
}

impl Parse for Parsed {
    fn parse(input: ParseStream<'_>) -> syn::Result<Parsed> {
        input.parse().map(|DeriveInput { ident, .. }| Parsed { ident })
    }
}

impl ToTokens for Parsed {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Parsed { ident } = self;
        quote! {
            impl<'arriving> ::serde::Deserialize<'arriving> for #ident {
                fn deserialize<Arriving: ::serde::Deserializer<'arriving>>(
                    arriving: Arriving,
                ) -> ::core::result::Result<Self, Arriving::Error> {
                    let text = <::std::string::String as ::serde::Deserialize>::deserialize(arriving)?;
                    <Self as ::core::str::FromStr>::from_str(&text).map_err(::serde::de::Error::custom)
                }
            }
        }
        .to_tokens(tokens);
    }
}
