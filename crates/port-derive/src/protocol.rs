use expand::Expansion;
use proc_macro2::TokenStream;
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::{DeriveInput, Error, Ident, LitStr, Token};

#[derive(Debug)]
pub struct Protocol;

#[derive(Debug)]
struct Named;

impl Protocol {
    const ATTRIBUTE: &'static str = "protocol";
    const NAME: &'static str = "name";
    const UNNAMED: &'static str = "a protocol names the text format it parses or renders: #[protocol(name = \"...\")]";
}

impl Parse for Named {
    fn parse(input: ParseStream<'_>) -> syn::Result<Named> {
        let key = input.parse::<Ident>()?;
        input.parse::<Token![=]>()?;
        let text = input.parse::<LitStr>()?;
        let named = text.value().chars().next().map(|_first| Named);
        let keyed = (key == Protocol::NAME).then_some(named);
        keyed.flatten().ok_or_else(|| Error::new(key.span(), Protocol::UNNAMED))
    }
}

impl Expansion for Protocol {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream> {
        let name = &input.ident;
        let marked = input.attrs.iter().find(|attribute| attribute.path().is_ident(Protocol::ATTRIBUTE));
        marked.ok_or_else(|| Error::new_spanned(name, Protocol::UNNAMED))?.parse_args::<Named>()?;
        let (implemented, arguments, bounds) = input.generics.split_for_impl();
        Ok(quote! {
            impl #implemented ::port_core::Protocol for #name #arguments #bounds {}
        })
    }
}
