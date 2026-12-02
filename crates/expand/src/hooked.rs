use proc_macro2::TokenStream;
use quote::ToTokens;
use syn::parse::{Parse, ParseStream};
use syn::{Error, ImplItem, ItemImpl, parse_quote};

use crate::Expansion;

#[derive(Debug)]
pub struct Hooked(ItemImpl);

impl Parse for Hooked {
    fn parse(input: ParseStream<'_>) -> syn::Result<Hooked> {
        input.parse::<ItemImpl>().map(Hooked)
    }
}

impl Expansion for Hooked {
    fn expansion(self) -> syn::Result<TokenStream> {
        let Hooked(mut implemented) = self;
        let written = implemented
            .items
            .iter()
            .map(|item| match item {
                ImplItem::Fn(hook) => Ok(hook.sig.ident.clone()),
                _ => {
                    Err(Error::new_spanned(item, "a hooked impl holds only hooks, so the walk knows each one it calls"))
                }
            })
            .collect::<syn::Result<Vec<_>>>()?;
        let subscribed: ImplItem = parse_quote! {
            const HOOKED: crate::hooks::Hooked = crate::hooks::Hooked {
                #(#written: crate::hooks::Hook::Written,)*
                ..crate::hooks::Hooked::INHERITED
            };
        };
        implemented.items.push(subscribed);
        Ok(implemented.into_token_stream())
    }
}
