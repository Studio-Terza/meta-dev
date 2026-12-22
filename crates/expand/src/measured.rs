use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, Error, Member};

use crate::{Expansion, Input};

#[derive(Debug)]
pub struct Measured;

impl Measured {
    const UNFIELDED: &'static str = "Measure derives on a struct, whose fields are joined one by one";
}

impl Expansion for Input<Measured> {
    fn expansion(self) -> syn::Result<TokenStream> {
        let input = self.into_inner();
        let name = &input.ident;
        let Data::Struct(shape) = &input.data else { return Err(Error::new_spanned(name, Measured::UNFIELDED)) };
        let members: Vec<Member> = shape.fields.members().collect();
        let (implemented, arguments, bounds) = input.generics.split_for_impl();
        Ok(quote! {
            impl #implemented ::pipeline::Measure for #name #arguments #bounds {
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
            }
        })
    }
}
