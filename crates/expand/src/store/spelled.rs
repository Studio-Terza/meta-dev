use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput};

use crate::Expansion;

#[derive(Debug)]
pub struct Spelled;

impl Expansion for Spelled {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream> {
        let name = &input.ident;
        let (implemented, arguments, bounds) = input.generics.split_for_impl();
        let misspelled = quote!(::store_ports::ColumnFailure::Misspelled);
        let read = match &input.data {
            Data::Enum(_) => quote! {
                let mut variants = <Self as ::newtype::Enumerated>::VARIANTS.iter().copied();
                let read = variants.find(|variant| ::std::string::ToString::to_string(variant) == raw);
                ::core::option::Option::ok_or_else(read, || #misspelled(::store_ports::Cause::told(&raw)))
            },
            Data::Struct(_) | Data::Union(_) => quote! {
                ::core::result::Result::map_err(::core::str::FromStr::from_str(&raw), |unknown| {
                    #misspelled(::store_ports::Cause::told(&unknown))
                })
            },
        };
        Ok(quote! {
            impl #implemented ::store_ports::Column for #name #arguments #bounds {
                type Raw = ::std::string::String;

                fn argument(&self) -> ::store_ports::Argument {
                    ::store_ports::Argument::Text(::std::string::ToString::to_string(self))
                }

                fn from_raw(raw: ::std::string::String) -> ::core::result::Result<Self, ::store_ports::ColumnFailure> {
                    #read
                }
            }
        })
    }
}
