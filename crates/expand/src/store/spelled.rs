use proc_macro2::TokenStream;
use quote::quote;
use syn::DeriveInput;

use crate::Expansion;

#[derive(Debug)]
pub struct Spelled;

impl Expansion for Spelled {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream> {
        let name = &input.ident;
        let (implemented, arguments, bounds) = input.generics.split_for_impl();
        Ok(quote! {
            impl #implemented ::store_ports::Column for #name #arguments #bounds {
                type Raw = ::std::string::String;

                fn argument(&self) -> ::store_ports::Argument {
                    ::store_ports::Argument::Text(::std::string::ToString::to_string(self))
                }

                fn from_raw(raw: ::std::string::String) -> ::core::result::Result<Self, ::store_ports::ColumnFailure> {
                    ::core::result::Result::map_err(::core::str::FromStr::from_str(&raw), |unknown| {
                        ::store_ports::ColumnFailure::Misspelled(::store_ports::Cause::told(&unknown))
                    })
                }
            }
        })
    }
}
