use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream};
use syn::{Ident, ItemEnum};

#[derive(Debug)]
pub struct Spelled {
    ident: Ident,
}

impl Parse for Spelled {
    fn parse(input: ParseStream<'_>) -> syn::Result<Spelled> {
        input.parse().map(|ItemEnum { ident, .. }| Spelled { ident })
    }
}

impl ToTokens for Spelled {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Spelled { ident } = self;
        quote! {
            impl ::store_ports::Column for #ident {
                type Raw = ::store_ports::Textual;

                fn argument(&self) -> ::core::result::Result<::store_ports::Argument, ::store_ports::ColumnFailure> {
                    ::core::result::Result::Ok(::store_ports::Argument::Text(::std::string::ToString::to_string(self)))
                }

                fn from_raw(raw: Self::Raw) -> ::core::result::Result<Self, ::store_ports::ColumnFailure> {
                    raw.named()
                }
            }
        }
        .to_tokens(tokens);
    }
}
