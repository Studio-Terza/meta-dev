use proc_macro2::TokenStream;
use quote::quote;

use crate::{Expansion, Input};

#[derive(Debug)]
pub struct Real;

impl Expansion for Input<Real> {
    fn expansion(self) -> syn::Result<TokenStream> {
        let input = self.into_inner();
        let name = &input.ident;
        let (implemented, arguments, bounds) = input.generics.split_for_impl();
        Ok(quote! {
            impl #implemented ::port_core::Real for #name #arguments #bounds {}
        })
    }
}
