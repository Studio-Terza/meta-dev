use proc_macro2::TokenStream;
use quote::quote;
use syn::Type;

use crate::{Expansion, Input};

#[derive(Debug)]
pub struct Request;

impl Request {
    const ANSWER: &'static str = "answer";
    const UNANSWERED: &'static str = "a request names its answer: #[answer(Type)]";
}

impl Expansion for Input<Request> {
    fn expansion(self) -> syn::Result<TokenStream> {
        let input = self.into_inner();
        let name = &input.ident;
        let named = input.attrs.iter().find(|attribute| attribute.path().is_ident(Request::ANSWER));
        let answer: Type = named.ok_or_else(|| syn::Error::new_spanned(name, Request::UNANSWERED))?.parse_args()?;
        let (implemented, arguments, bounds) = input.generics.split_for_impl();
        Ok(quote! {
            impl #implemented ::port_core::Request for #name #arguments #bounds {
                type Answer = #answer;
            }
        })
    }
}
