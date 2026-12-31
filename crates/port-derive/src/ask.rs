use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream};
use syn::{DeriveInput, Error, Generics, Ident, Token, Type};

mod keyword {
    syn::custom_keyword!(Answer);
}

#[derive(Debug)]
pub struct Ask {
    ident: Ident,
    generics: Generics,
    answer: Type,
}

impl Ask {
    const ATTRIBUTE: &'static str = "ask";
    const UNMARKED: &'static str = "an op names its answer: #[ask(Answer = Type)]";
}

impl Parse for Ask {
    fn parse(input: ParseStream<'_>) -> syn::Result<Ask> {
        let DeriveInput { attrs, ident, generics, .. } = input.parse()?;
        let marked = attrs.iter().find(|attribute| attribute.path().is_ident(Ask::ATTRIBUTE));
        let answer = marked.ok_or_else(|| Error::new_spanned(&ident, Ask::UNMARKED))?.parse_args_with(
            |said: ParseStream<'_>| {
                said.parse::<keyword::Answer>()?;
                said.parse::<Token![=]>()?;
                said.parse()
            },
        )?;
        Ok(Ask { ident, generics, answer })
    }
}

impl ToTokens for Ask {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Ask { ident, generics, answer } = self;
        let (implemented, arguments, bounds) = generics.split_for_impl();
        quote! {
            impl #implemented ::port_core::Ask for #ident #arguments #bounds {
                type Answer = #answer;
            }
        }
        .to_tokens(tokens);
    }
}
