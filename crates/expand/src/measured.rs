use proc_macro2::TokenStream;
use quote::quote;
use syn::{Attribute, Data, DeriveInput, Error, Member, Result};

use crate::Expansion;

#[derive(Debug)]
pub struct Measured;

mod keyword {
    syn::custom_keyword!(saturating);
}

#[derive(Clone, Copy, Debug)]
enum Adding {
    Measured,
    Saturating,
}

impl Measured {
    const UNFIELDED: &'static str = "Measure derives on a struct, whose fields are joined one by one";
}

impl Adding {
    const ATTRIBUTE: &'static str = "measure";

    fn declared(attributes: &[Attribute]) -> Result<Adding> {
        let declared = attributes.iter().find(|attribute| attribute.path().is_ident(Adding::ATTRIBUTE));
        declared.map_or(Ok(Adding::Measured), |attribute| {
            attribute.parse_args::<keyword::saturating>().map(|_saturating| Adding::Saturating)
        })
    }

    fn joining(self, members: &[Member]) -> TokenStream {
        match self {
            Adding::Measured => quote! {
                fn joined(self, other: Self) -> Self {
                    Self { #(#members: ::pipeline::Measure::joined(self.#members, other.#members),)* }
                }

                fn total(all: impl ::core::iter::IntoIterator<Item = Self>) -> Self {
                    let mut read: ::std::vec::Vec<Self> = ::core::iter::Iterator::collect(all.into_iter());
                    Self {
                        #(#members: ::pipeline::Measure::total(
                            read.iter_mut().map(|each| ::core::mem::take(&mut each.#members)),
                        ),)*
                    }
                }
            },
            Adding::Saturating => quote! {
                fn joined(self, other: Self) -> Self {
                    Self { #(#members: self.#members.saturating_add(other.#members),)* }
                }
            },
        }
    }
}

impl Expansion for Measured {
    fn expansion(input: DeriveInput) -> Result<TokenStream> {
        let name = &input.ident;
        let Data::Struct(shape) = &input.data else { return Err(Error::new_spanned(name, Measured::UNFIELDED)) };
        let members: Vec<Member> = shape.fields.members().collect();
        let joining = Adding::declared(&input.attrs)?.joining(&members);
        let (implemented, arguments, bounds) = input.generics.split_for_impl();
        Ok(quote! {
            impl #implemented ::pipeline::Measure for #name #arguments #bounds {
                #joining
            }
        })
    }
}
