use quote::quote;

use crate::expansion::Expansion;
use crate::item::{Fields, Item, Shape};
use crate::named::Named;
use crate::refused::Refused;
use crate::typed::{Applying, Typed};
use crate::written::Written;

#[derive(Debug)]
pub(crate) struct Next;

#[derive(Debug, thiserror::Error)]
enum Refusal {
    #[error(
        "a Next enum holds only states and outcomes, each variant one unnamed field: Variant(State) or Variant(Ended<Outcome>)"
    )]
    Unbranched,
}

impl Expansion for Next {
    fn expansion(item: Item) -> Result<Written, Refused> {
        let Item { name, own, generic, shape, .. } = item;
        let Shape::Enum(branches) = &shape else { return Err(Refused::at(&name, Refusal::Unbranched)) };
        let states = branches.iter().map(|branch| match &branch.fields {
            Fields::Unnamed(fields) => match fields.as_slice() {
                [field] => Ok((&branch.name, &field.held)),
                _ => Err(Refused::at(&branch.name, Refusal::Unbranched)),
            },
            Fields::Named(_) => Err(Refused::at(&branch.name, Refusal::Unbranched)),
        });
        let (variants, held): (Vec<&Named>, Vec<&Typed>) = states.collect::<Result<Vec<_>, _>>()?.into_iter().unzip();
        let first = held.first().ok_or_else(|| Refused::at(&name, Refusal::Unbranched))?;
        let applied = held.iter().filter_map(|state| state.applied());
        let ended = applied
            .filter(|state| state.called.among() == Some(Applying::Ended))
            .find_map(|state| state.to.into_iter().next())
            .map_or_else(|| quote!(<#first as ::machine::Driven>::Ended), |outcome| quote!(#outcome));
        let body = quote! {
            type Ended = #ended;

            fn driven<Answers: ::machine::Answerer>(
                self,
                tape: ::machine::Tape<Answers>,
            ) -> ::machine::Played<#ended> {
                match self { #(Self::#variants(next) => ::machine::Driven::driven(next, tape),)* }
            }
        };
        Ok(generic.implemented(&quote!(::machine::Driven for #own), &body))
    }
}
