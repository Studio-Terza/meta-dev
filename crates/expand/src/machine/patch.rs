use quote::quote;

use crate::expansion::Expansion;
use crate::item::{Field, Fields, Item, Shape};
use crate::named::{Made, Named};
use crate::refused::Refused;
use crate::typed::Mapped;
use crate::written::Written;

#[derive(Debug)]
pub(crate) struct Patch;

#[derive(Debug, thiserror::Error)]
enum Refusal {
    #[error("Patch derives on a struct of named fields")]
    Unnamed,
}

#[derive(Debug)]
struct Patched {
    declared: Written,
    between: Written,
    acted: Written,
}

impl From<&Field> for Patched {
    fn from(field: &Field) -> Patched {
        let Field { name, held, .. } = field;
        match Mapped::try_from(held) {
            Ok(Mapped { key, state }) => {
                let between = quote! {
                    #name: before.#name.keys().filter(|key| !after.#name.contains_key(*key))
                        .map(|key| (::core::clone::Clone::clone(key), ::core::option::Option::None))
                        .chain(after.#name.iter().filter(|(key, state)| before.#name.get(*key) != ::core::option::Option::Some(*state))
                            .map(|(key, state)| (::core::clone::Clone::clone(key), ::core::option::Option::Some(::core::clone::Clone::clone(state)))))
                        .collect()
                };
                let acted = quote! {
                    {
                        let patched = patch.#name;
                        let kept: ::std::vec::Vec<_> = ::core::mem::take(&mut self.#name)
                            .into_iter()
                            .filter(|(key, _state)| !patched.contains_key(key))
                            .collect();
                        let fresh = patched
                            .into_iter()
                            .filter_map(|(key, slot)| ::core::option::Option::map(slot, |state| (key, state)));
                        self.#name = kept.into_iter().chain(fresh).collect();
                    }
                };
                Patched {
                    declared: quote!(#name: ::std::collections::BTreeMap<#key, ::core::option::Option<#state>>).into(),
                    between: between.into(),
                    acted: acted.into(),
                }
            }
            Err(_unmapped) => {
                let between = quote! {
                    #name: ::core::option::Option::Some(::core::clone::Clone::clone(&after.#name)).filter(|state| *state != before.#name)
                };
                let acted = quote! {
                    if let ::core::option::Option::Some(state) = patch.#name { self.#name = state; }
                };
                Patched {
                    declared: quote!(#name: ::core::option::Option<#held>).into(),
                    between: between.into(),
                    acted: acted.into(),
                }
            }
        }
    }
}

impl Expansion for Patch {
    fn expansion(item: Item) -> Result<Written, Refused> {
        let Item { name, visible, shape, .. } = item;
        let Shape::Struct(Fields::Named(fields)) = &shape else { return Err(Refused::at(&name, Refusal::Unnamed)) };
        let patch = Named::from(Made::Patch(&name));
        let patched: Vec<Patched> = fields.iter().map(Patched::from).collect();
        let declared = patched.iter().map(|field| &field.declared);
        let between = patched.iter().map(|field| &field.between);
        let acted = patched.iter().map(|field| &field.acted);
        let expansion = quote! {
            #[derive(::core::clone::Clone, ::core::fmt::Debug, ::core::default::Default, ::core::cmp::PartialEq)]
            #visible struct #patch {
                #(#declared,)*
            }

            impl ::machine::Patch for #name {
                type Patch = #patch;

                fn between(before: &#name, after: &#name) -> #patch {
                    #patch { #(#between,)* }
                }

                fn act(&mut self, patch: #patch) {
                    #(#acted)*
                }
            }
        };
        Ok(expansion.into())
    }
}
