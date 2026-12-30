use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Error};

use crate::Expansion;

#[derive(Debug)]
pub struct Spelled;

impl Spelled {
    const UNNAMED: &'static str = "a spelled column is an enum, stored as the name of its variant";
}

impl Expansion for Spelled {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream> {
        let name = &input.ident;
        let (implemented, arguments, bounds) = input.generics.split_for_impl();
        match &input.data {
            Data::Struct(_) | Data::Union(_) => Err(Error::new_spanned(name, Spelled::UNNAMED)),
            Data::Enum(_) => Ok(quote! {
                impl #implemented ::store_ports::Column for #name #arguments #bounds {
                    type Raw = ::store_ports::Textual;

                    fn argument(&self) -> ::core::result::Result<::store_ports::Argument, ::store_ports::ColumnFailure> {
                        ::core::result::Result::Ok(::store_ports::Argument::Text(::std::string::ToString::to_string(self)))
                    }

                    fn from_raw(raw: Self::Raw) -> ::core::result::Result<Self, ::store_ports::ColumnFailure> {
                        raw.named()
                    }
                }
            }),
        }
    }
}
