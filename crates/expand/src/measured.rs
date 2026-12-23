use quote::quote;

use crate::expansion::Expansion;
use crate::item::{Item, Shape};
use crate::marks::{Marker, Settings};
use crate::named::Named;
use crate::refused::Refused;
use crate::written::Written;

#[derive(Debug)]
pub(crate) struct Measured;

#[derive(strum::Display, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "lowercase")]
enum Adding {
    Saturating,
}

#[derive(Debug, thiserror::Error)]
enum Refusal {
    #[error("Measure derives on a struct, whose fields are joined one by one")]
    Unfielded,
}

impl Expansion for Measured {
    fn expansion(item: Item) -> Result<Written, Refused> {
        let Item { own, name, marks, generic, .. } = &item;
        let Shape::Struct(fields) = &item.shape else { return Err(Refused::at(name, Refusal::Unfielded)) };
        let members: Vec<&Named> = fields.as_ref().iter().map(|field| &field.name).collect();
        let settings: Settings<Adding> = marks.read(Marker::Measure)?;
        let joining = settings.said(Adding::Saturating).map_or_else(
            || {
                quote! {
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
            },
            |_saturating| {
                quote! {
                    fn joined(self, other: Self) -> Self {
                        Self { #(#members: self.#members.saturating_add(other.#members),)* }
                    }
                }
            },
        );
        Ok(generic.implemented(&quote!(::pipeline::Measure for #own), &joining))
    }
}
