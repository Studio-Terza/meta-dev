use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream};
use syn::{DeriveInput, Generics, Ident};

#[derive(Debug)]
pub struct Op {
    ident: Ident,
    generics: Generics,
}

#[derive(Debug)]
pub struct Resource {
    ident: Ident,
}

impl Parse for Op {
    fn parse(input: ParseStream<'_>) -> syn::Result<Op> {
        input.parse().map(|DeriveInput { ident, generics, .. }| Op { ident, generics })
    }
}

impl Parse for Resource {
    fn parse(input: ParseStream<'_>) -> syn::Result<Resource> {
        input.parse().map(|DeriveInput { ident, .. }| Resource { ident })
    }
}

impl ToTokens for Op {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Op { ident, generics } = self;
        let (implemented, arguments, bounds) = generics.split_for_impl();
        quote! {
            impl #implemented ::port_core::Op for #ident #arguments #bounds {
                const NAME: &'static str = concat!(module_path!(), "::", stringify!(#ident));
            }
        }
        .to_tokens(tokens);
    }
}

impl ToTokens for Resource {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Resource { ident } = self;
        quote! {
            impl ::port_core::Resource for #ident {
                const NAME: &'static str = concat!(module_path!(), "::", stringify!(#ident));
                const RELEASE: &'static str = concat!(module_path!(), "::", stringify!(#ident), "::release");
            }
        }
        .to_tokens(tokens);
    }
}
