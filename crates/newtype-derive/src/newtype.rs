use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream};
use syn::{Error, Field, Ident, ItemStruct, Type};

#[derive(Debug)]
pub struct Newtype {
    ident: Ident,
    inner: Type,
}

#[derive(Debug)]
pub struct Display {
    ident: Ident,
}

#[derive(Debug)]
pub struct Deserialize {
    ident: Ident,
}

#[derive(Debug)]
pub struct Serialize {
    ident: Ident,
}

impl Newtype {
    const REFUSED: &'static str = "a newtype is a tuple struct with exactly one field";
}

impl Parse for Newtype {
    fn parse(input: ParseStream<'_>) -> syn::Result<Newtype> {
        let ItemStruct { ident, fields, .. } = input.parse()?;
        match <[Field; 1]>::try_from(Vec::from_iter(fields)) {
            Ok([Field { ident: None, ty, .. }]) => Ok(Newtype { ident, inner: ty }),
            Ok([Field { ident: Some(_), .. }]) | Err(_) => Err(Error::new_spanned(ident, Newtype::REFUSED)),
        }
    }
}

impl Parse for Display {
    fn parse(input: ParseStream<'_>) -> syn::Result<Display> {
        input.parse().map(|Newtype { ident, .. }| Display { ident })
    }
}

impl Parse for Deserialize {
    fn parse(input: ParseStream<'_>) -> syn::Result<Deserialize> {
        input.parse().map(|Newtype { ident, .. }| Deserialize { ident })
    }
}

impl Parse for Serialize {
    fn parse(input: ParseStream<'_>) -> syn::Result<Serialize> {
        input.parse().map(|Newtype { ident, .. }| Serialize { ident })
    }
}

impl ToTokens for Newtype {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Newtype { ident, inner } = self;
        quote! {
            impl ::newtype::Newtype for #ident {
                type Inner = #inner;

                fn new(inner: Self::Inner) -> Self {
                    Self(inner)
                }
            }
        }
        .to_tokens(tokens);
    }
}

impl ToTokens for Display {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Display { ident } = self;
        quote! {
            impl ::core::fmt::Display for #ident {
                fn fmt(&self, formatter: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                    ::core::fmt::Display::fmt(&self.0, formatter)
                }
            }
        }
        .to_tokens(tokens);
    }
}

impl ToTokens for Deserialize {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Deserialize { ident } = self;
        quote! {
            impl<'arriving> ::serde::Deserialize<'arriving> for #ident {
                fn deserialize<Arriving: ::serde::Deserializer<'arriving>>(
                    arriving: Arriving,
                ) -> ::core::result::Result<Self, Arriving::Error> {
                    ::serde::Deserialize::deserialize(arriving).map(Self)
                }
            }
        }
        .to_tokens(tokens);
    }
}

impl ToTokens for Serialize {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Serialize { ident } = self;
        quote! {
            impl ::json_ports::Provenance for #ident {
                type Origin = ::json_ports::Ours;
            }

            impl ::serde::Serialize for #ident {
                fn serialize<Leaving: ::serde::Serializer>(
                    &self,
                    leaving: Leaving,
                ) -> ::core::result::Result<Leaving::Ok, Leaving::Error> {
                    ::serde::Serialize::serialize(&self.0, leaving)
                }
            }
        }
        .to_tokens(tokens);
    }
}
