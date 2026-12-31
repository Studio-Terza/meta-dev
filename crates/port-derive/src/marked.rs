use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream};
use syn::{DeriveInput, Generics, Ident};

#[derive(Debug)]
pub struct Protocol {
    ident: Ident,
    generics: Generics,
}

#[derive(Debug)]
pub struct Real {
    ident: Ident,
    generics: Generics,
}

impl Parse for Protocol {
    fn parse(input: ParseStream<'_>) -> syn::Result<Protocol> {
        input.parse().map(|DeriveInput { ident, generics, .. }| Protocol { ident, generics })
    }
}

impl Parse for Real {
    fn parse(input: ParseStream<'_>) -> syn::Result<Real> {
        input.parse().map(|DeriveInput { ident, generics, .. }| Real { ident, generics })
    }
}

impl ToTokens for Protocol {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Protocol { ident, generics } = self;
        let (implemented, arguments, bounds) = generics.split_for_impl();
        quote!(impl #implemented ::port_core::Protocol for #ident #arguments #bounds {}).to_tokens(tokens);
    }
}

impl ToTokens for Real {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Real { ident, generics } = self;
        let (implemented, arguments, bounds) = generics.split_for_impl();
        quote!(impl #implemented ::port_core::Real for #ident #arguments #bounds {}).to_tokens(tokens);
    }
}
