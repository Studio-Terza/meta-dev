use proc_macro2::TokenStream;
use quote::quote;
use syn::punctuated::Punctuated;
use syn::{Error, Expr, ExprLit, Lit, LitStr, Meta, Token};

use crate::{Expansion, Input};

#[derive(Debug)]
pub struct Protocol;

impl Protocol {
    const ATTRIBUTE: &'static str = "protocol";
    const NAME: &'static str = "name";
    const UNNAMED: &'static str = "a protocol names the text format it parses or renders: #[protocol(name = \"...\")]";

    fn named(meta: &Meta) -> Option<&LitStr> {
        match meta {
            Meta::NameValue(pair) if pair.path.is_ident(Protocol::NAME) => match &pair.value {
                Expr::Lit(ExprLit { lit: Lit::Str(text), .. }) => Some(text).filter(|named| !named.value().is_empty()),
                _ => None,
            },
            Meta::NameValue(_) | Meta::Path(_) | Meta::List(_) => None,
        }
    }
}

impl Expansion for Input<Protocol> {
    fn expansion(self) -> syn::Result<TokenStream> {
        let input = self.into_inner();
        let name = &input.ident;
        let marked = input.attrs.iter().filter(|attribute| attribute.path().is_ident(Protocol::ATTRIBUTE));
        let metas = marked
            .map(|attribute| attribute.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated))
            .collect::<syn::Result<Vec<_>>>()?;
        metas.iter().flatten().find_map(Protocol::named).ok_or_else(|| Error::new_spanned(name, Protocol::UNNAMED))?;
        let (implemented, arguments, bounds) = input.generics.split_for_impl();
        Ok(quote! {
            impl #implemented ::port_core::Protocol for #name #arguments #bounds {}
        })
    }
}
