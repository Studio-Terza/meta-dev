use proc_macro2::TokenStream;
use quote::quote;

use syn::{DeriveInput, Result};

use crate::Expansion;

#[derive(Debug)]
pub struct Real;

impl Expansion for Real {
    fn expansion(input: DeriveInput) -> Result<TokenStream> {
        let name = &input.ident;
        let (implemented, arguments, bounds) = input.generics.split_for_impl();
        Ok(quote! {
            impl #implemented ::port_core::Real for #name #arguments #bounds {}
        })
    }
}
