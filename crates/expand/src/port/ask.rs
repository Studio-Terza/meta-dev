use proc_macro2::TokenStream;
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::{Error, Ident, Token, Type};

use crate::{Expansion, Input};

#[derive(Debug)]
pub struct Ask;

#[derive(Debug)]
struct Answer(Type);

impl Ask {
    const ATTRIBUTE: &'static str = "ask";
    const ANSWER: &'static str = "Answer";
    const UNMARKED: &'static str = "an op names its answer: #[ask(Answer = Type)]";
}

impl Parse for Answer {
    fn parse(input: ParseStream<'_>) -> syn::Result<Answer> {
        let key = input.parse::<Ident>()?;
        input.parse::<Token![=]>()?;
        let answer = Answer(input.parse::<Type>()?);
        (key == Ask::ANSWER).then_some(answer).ok_or_else(|| Error::new(key.span(), Ask::UNMARKED))
    }
}

impl Expansion for Input<Ask> {
    fn expansion(self) -> syn::Result<TokenStream> {
        let input = self.into_inner();
        let marked = input.attrs.iter().find(|attribute| attribute.path().is_ident(Ask::ATTRIBUTE));
        let unmarked = || Error::new_spanned(&input.ident, Ask::UNMARKED);
        let Answer(answer) = marked.ok_or_else(unmarked)?.parse_args::<Answer>()?;
        let name = &input.ident;
        let (implemented, arguments, bounds) = input.generics.split_for_impl();
        Ok(quote! {
            impl #implemented ::port_core::Ask for #name #arguments #bounds {
                type Answer = #answer;
            }
        })
    }
}
